use crate::{vertex::Vertex, wgpu_context::WgpuContext};
use splash2d_core::engine::geometry::entity_store::ShapeId;

#[derive(Debug, Clone, Default)]
pub struct ShapeUniform {
    pub(crate) shape_range: std::ops::Range<u32>,
    pub(crate) stroke_range: std::ops::Range<u32>,
    pub(crate) texture_bind_group: Option<wgpu::BindGroup>,
    pub(crate) texture: Option<wgpu::Texture>,
    pub(crate) texture_id: Option<u64>,
    pub(crate) has_material: bool,
    pub(crate) has_elements: bool,
}

pub fn triangulate_stroke_quad(vertices: [Vertex; 4]) -> Vec<Vertex> {
    vec![
        // Triangle 1
        vertices[0],
        vertices[1],
        vertices[3],
        // Triangle 2
        vertices[3],
        vertices[2],
        vertices[1],
    ]
}

pub fn generate_end_cap(
    v_outer: &Vertex,
    v_inner: &Vertex,
    scaled_tangent: &Vertex,
    is_start: bool,
) -> Vec<Vertex> {
    let sign = if is_start { -1.0 } else { 1.0 };

    let cap = |v: &Vertex| Vertex {
        position: v.position,
        color: v.color,
        uv: [
            v.uv[0] + (scaled_tangent.position[0] * sign),
            v.uv[1] + (scaled_tangent.position[1] * sign),
        ],
        shape_index: v.shape_index,
    };

    let cap_outer = cap(v_outer);
    let cap_inner = cap(v_inner);

    triangulate_stroke_quad([cap_outer, *v_outer, *v_inner, cap_inner])
}

pub fn get_stroke_shape(vertices: &[Vertex], thickness: f32) -> Vec<Vertex> {
    let mut stroke_vertices = Vec::new();
    if vertices.len() < 2 {
        return stroke_vertices;
    }

    let half_thick = thickness / 2.0;
    let tolerance = 1e-5;
    let first_vertex = vertices[0];
    let last_vertex = vertices[vertices.len() - 1];

    let mut prev_outer = Vertex::default();
    let mut prev_inner = Vertex::default();

    let is_closed = vertices.len() > 2
        && (first_vertex.position[0] - last_vertex.position[0]).abs() < tolerance
        && (first_vertex.position[1] - last_vertex.position[1]).abs() < tolerance;

    for i in 0..vertices.len() {
        let p1 = vertices[i];

        let p0 = if i == 0 {
            if is_closed {
                vertices[vertices.len() - 2]
            } else {
                p1
            }
        } else {
            vertices[i - 1]
        };

        let p2 = if i == vertices.len() - 1 {
            if is_closed {
                vertices[1]
            } else {
                p1
            }
        } else {
            vertices[i + 1]
        };

        let v1 = p1 - p0;
        let v2 = p2 - p1;

        let len1 = v1.length();
        let len2 = v2.length();

        let is_start = !is_closed && i == 0;
        let is_end = !is_closed && i == vertices.len() - 1;

        let miter_normal = if len1 > tolerance && len2 > tolerance && !is_start && !is_end {
            let n1 = (v1 / len1).perpendicular();
            let n2 = (v2 / len2).perpendicular();

            let sum_n = n1 + n2;
            let sum_len_sq = sum_n.squared_length();

            if sum_len_sq > tolerance {
                let dot = n1.dot(&n2);
                // Max miter limit to prevent excessively long spikes on sharp inner angles
                let miter_scale = (1.0 / (1.0 + dot)).min(10.0);
                sum_n * miter_scale
            } else {
                n1
            }
        } else if len1 > tolerance {
            (v1 / len1).perpendicular()
        } else if len2 > tolerance {
            (v2 / len2).perpendicular()
        } else {
            Vertex::default()
        };

        let scaled_normal = miter_normal * half_thick;

        // Compute tangent for end caps
        let tangent_dir = if is_start && len2 > tolerance {
            v2 / len2
        } else if is_end && len1 > tolerance {
            v1 / len1
        } else {
            Vertex::default()
        };
        let scaled_tangent = tangent_dir * half_thick;

        let v_outer = Vertex {
            position: [vertices[i].position[0], vertices[i].position[1], 1.0],
            color: vertices[i].color,
            uv: [scaled_normal.position[0], scaled_normal.position[1]],
            shape_index: vertices[i].shape_index,
        };
        let v_inner = Vertex {
            position: [vertices[i].position[0], vertices[i].position[1], -1.0],
            color: vertices[i].color,
            uv: [-scaled_normal.position[0], -scaled_normal.position[1]],
            shape_index: vertices[i].shape_index,
        };

        if is_start {
            let cap_verts = generate_end_cap(&v_outer, &v_inner, &scaled_tangent, true);
            stroke_vertices.extend_from_slice(&cap_verts);
        }

        if i > 0 {
            let rect_verts = triangulate_stroke_quad([prev_outer, v_outer, v_inner, prev_inner]);
            stroke_vertices.extend_from_slice(&rect_verts);
        }

        if is_end {
            let cap_verts = generate_end_cap(&v_outer, &v_inner, &scaled_tangent, false);
            stroke_vertices.extend_from_slice(&cap_verts);
        }

        prev_outer = v_outer;
        prev_inner = v_inner;
    }

    stroke_vertices
}

pub fn register_shape_uniform(
    _shape_id: ShapeId,
    _context: &WgpuContext,
    texture_bind_group: Option<wgpu::BindGroup>,
    texture: Option<wgpu::Texture>,
    texture_id: Option<u64>,
) -> ShapeUniform {
    ShapeUniform {
        shape_range: 0..0,
        stroke_range: 0..0,
        texture_bind_group,
        texture,
        texture_id,
        has_material: false,
        has_elements: false,
    }
}
