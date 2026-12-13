use crate::engine::geometry::entity_store::ShapeId;

/// A bounding box used by the QuadTree.
/// Coordinates are (min_x, min_y, max_x, max_y).
pub type QuadAABB = (f32, f32, f32, f32);

#[derive(Clone, Debug)]
pub struct QuadTreeNode {
    pub bounds: QuadAABB,
    pub items: Vec<(ShapeId, QuadAABB)>,
    pub children: Option<[usize; 4]>,
}

impl QuadTreeNode {
    pub fn new(bounds: QuadAABB) -> Self {
        Self {
            bounds,
            items: Vec::new(),
            children: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct QuadTree {
    pub nodes: Vec<QuadTreeNode>,
    pub max_objects_per_node: usize,
    pub max_depth: usize,
}

impl Default for QuadTree {
    fn default() -> Self {
        Self::new((0.0, 0.0, 1000.0, 1000.0), 10, 5)
    }
}

impl QuadTree {
    pub fn new(bounds: QuadAABB, max_objects_per_node: usize, max_depth: usize) -> Self {
        let root = QuadTreeNode::new(bounds);
        Self {
            nodes: vec![root],
            max_objects_per_node,
            max_depth,
        }
    }

    pub fn reset(&mut self, bounds: QuadAABB) {
        self.nodes.clear();
        self.nodes.push(QuadTreeNode::new(bounds));
    }

    pub fn clear(&mut self) {
        self.reset((0.0, 0.0, 1000.0, 1000.0));
    }

    pub fn rebuild(&mut self, items: &[(ShapeId, QuadAABB)]) {
        if items.is_empty() {
            self.clear();
            return;
        }

        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;

        for &(_, aabb) in items {
            min_x = min_x.min(aabb.0);
            min_y = min_y.min(aabb.1);
            max_x = max_x.max(aabb.2);
            max_y = max_y.max(aabb.3);
        }

        if min_x >= max_x || min_y >= max_y {
            min_x = 0.0;
            min_y = 0.0;
            max_x = 1000.0;
            max_y = 1000.0;
        }

        self.reset((min_x, min_y, max_x, max_y));

        for &(id, aabb) in items {
            self.insert(id, aabb);
        }
    }

    pub fn insert(&mut self, id: ShapeId, aabb: QuadAABB) {
        self.insert_to_node(0, 0, id, aabb);
    }

    fn insert_to_node(&mut self, node_idx: usize, depth: usize, id: ShapeId, aabb: QuadAABB) {
        // If this node has children, try to push down
        if self.nodes[node_idx].children.is_some() {
            let children = self.nodes[node_idx].children.unwrap();
            for &child_idx in &children {
                let child_bounds = self.nodes[child_idx].bounds;
                if Self::aabb_intersects(child_bounds, aabb) {
                    self.insert_to_node(child_idx, depth + 1, id, aabb);
                }
            }
            return;
        }

        // Add to this node
        self.nodes[node_idx].items.push((id, aabb));

        // Subdivide if needed
        if self.nodes[node_idx].items.len() > self.max_objects_per_node && depth < self.max_depth {
            let bounds = self.nodes[node_idx].bounds;
            let mid_x = (bounds.0 + bounds.2) / 2.0;
            let mid_y = (bounds.1 + bounds.3) / 2.0;

            let c1 = self.create_node((bounds.0, bounds.1, mid_x, mid_y)); // TL
            let c2 = self.create_node((mid_x, bounds.1, bounds.2, mid_y)); // TR
            let c3 = self.create_node((bounds.0, mid_y, mid_x, bounds.3)); // BL
            let c4 = self.create_node((mid_x, mid_y, bounds.2, bounds.3)); // BR

            self.nodes[node_idx].children = Some([c1, c2, c3, c4]);

            // Re-distribute items
            let items = std::mem::take(&mut self.nodes[node_idx].items);
            for (item_id, item_aabb) in items {
                for &child_idx in &[c1, c2, c3, c4] {
                    let child_bounds = self.nodes[child_idx].bounds;
                    if Self::aabb_intersects(child_bounds, item_aabb) {
                        self.insert_to_node(child_idx, depth + 1, item_id, item_aabb);
                    }
                }
            }
        }
    }

    fn create_node(&mut self, bounds: QuadAABB) -> usize {
        let idx = self.nodes.len();
        self.nodes.push(QuadTreeNode::new(bounds));
        idx
    }

    pub fn query_point(&self, point: (f32, f32), results: &mut Vec<ShapeId>) {
        if self.nodes.is_empty() {
            return;
        }
        self.query_point_node(0, point, results);
    }

    fn query_point_node(&self, node_idx: usize, point: (f32, f32), results: &mut Vec<ShapeId>) {
        let node = &self.nodes[node_idx];

        if !Self::bounds_contains_point(node.bounds, point) {
            return;
        }

        if let Some(children) = node.children {
            for &child_idx in &children {
                self.query_point_node(child_idx, point, results);
            }
        } else {
            for &(id, aabb) in &node.items {
                if Self::bounds_contains_point(aabb, point) && !results.contains(&id) {
                    results.push(id);
                }
            }
        }
    }

    pub fn query_range(&self, range: QuadAABB, results: &mut Vec<ShapeId>) {
        if self.nodes.is_empty() {
            return;
        }
        self.query_range_node(0, range, results);
    }

    fn query_range_node(&self, node_idx: usize, range: QuadAABB, results: &mut Vec<ShapeId>) {
        let node = &self.nodes[node_idx];
        if !Self::aabb_intersects(node.bounds, range) {
            return;
        }
        if let Some(children) = node.children {
            for &child_idx in &children {
                self.query_range_node(child_idx, range, results);
            }
        } else {
            for &(id, aabb) in &node.items {
                if Self::aabb_intersects(aabb, range) && !results.contains(&id) {
                    results.push(id);
                }
            }
        }
    }

    #[inline]
    fn bounds_contains_point(bounds: QuadAABB, point: (f32, f32)) -> bool {
        point.0 >= bounds.0 && point.0 <= bounds.2 && point.1 >= bounds.1 && point.1 <= bounds.3
    }

    #[inline]
    fn aabb_intersects(a: QuadAABB, b: QuadAABB) -> bool {
        a.0 <= b.2 && a.2 >= b.0 && a.1 <= b.3 && a.3 >= b.1
    }
}
