use crate::engine::geometry::path::{Path, PathCommand};
use crate::math::norm::n32;

pub trait InterpolationTrait {
    fn interpolate(&self, target: &Self, progress: f32) -> Self;
}

pub trait PathMatchPointCount {
    fn match_point_count(&mut self, target_count: usize);
}

impl InterpolationTrait for PathCommand {
    fn interpolate(&self, target: &PathCommand, progress: f32) -> PathCommand {
        match (self, target) {
            (PathCommand::Move { position: p1 }, PathCommand::Move { position: p2 }) => {
                PathCommand::Move {
                    position: p1.interpolate(p2, progress),
                }
            }
            (
                PathCommand::Line {
                    position: p1,
                    radius: r1,
                },
                PathCommand::Line {
                    position: p2,
                    radius: r2,
                },
            ) => PathCommand::Line {
                position: p1.interpolate(p2, progress),
                radius: n32::from(r1.value + (r2.value - r1.value) * progress),
            },
            (
                PathCommand::Quadratic {
                    control: c1,
                    position: p1,
                },
                PathCommand::Quadratic {
                    control: c2,
                    position: p2,
                },
            ) => PathCommand::Quadratic {
                control: c1.interpolate(c2, progress),
                position: p1.interpolate(p2, progress),
            },
            (
                PathCommand::Bezier {
                    control1: c1a,
                    control2: c1b,
                    position: p1,
                },
                PathCommand::Bezier {
                    control1: c2a,
                    control2: c2b,
                    position: p2,
                },
            ) => PathCommand::Bezier {
                control1: c1a.interpolate(c2a, progress),
                control2: c1b.interpolate(c2b, progress),
                position: p1.interpolate(p2, progress),
            },
            (
                PathCommand::Arc {
                    radius_x: rx1,
                    radius_y: ry1,
                    x_axis_rotation: rot1,
                    large_arc_flag: laf1,
                    sweep_flag: sf1,
                    position: p1,
                },
                PathCommand::Arc {
                    radius_x: rx2,
                    radius_y: ry2,
                    x_axis_rotation: rot2,
                    large_arc_flag: laf2,
                    sweep_flag: sf2,
                    position: p2,
                },
            ) => PathCommand::Arc {
                radius_x: n32::from(rx1.value + (rx2.value - rx1.value) * progress),
                radius_y: n32::from(ry1.value + (ry2.value - ry1.value) * progress),
                x_axis_rotation: rot1 + (rot2 - rot1) * progress,
                large_arc_flag: if progress >= 0.5 { *laf2 } else { *laf1 },
                sweep_flag: if progress >= 0.5 { *sf2 } else { *sf1 },
                position: p1.interpolate(p2, progress),
            },
            _ => {
                if progress >= 0.5 {
                    target.clone()
                } else {
                    self.clone()
                }
            }
        }
    }
}

impl InterpolationTrait for Path {
    fn interpolate(&self, target: &Path, progress: f32) -> Path {
        let len = self.points.len().min(target.points.len());
        let mut new_points = Vec::with_capacity(self.points.len().max(target.points.len()));

        for i in 0..len {
            new_points.push(self.points[i].interpolate(&target.points[i], progress));
        }

        // Handle mismatched lengths by simply appending or copying the remaining points
        if self.points.len() < target.points.len() && progress >= 0.5 {
            for i in len..target.points.len() {
                new_points.push(target.points[i].clone());
            }
        } else if self.points.len() > target.points.len() && progress < 0.5 {
            for i in len..self.points.len() {
                new_points.push(self.points[i].clone());
            }
        }

        Path::new(new_points, self.closed || target.closed)
    }
}

impl PathMatchPointCount for Path {
    fn match_point_count(&mut self, target_count: usize) {
        if self.points.len() == target_count || self.points.is_empty() {
            return;
        }

        while self.points.len() < target_count {
            let mut max_dist = -1.0;
            let mut insert_index = 0;
            let mut new_point = self.points[0].clone();

            for i in 0..self.points.len() {
                let next_idx = if i + 1 == self.points.len() {
                    if self.closed {
                        0
                    } else {
                        break;
                    }
                } else {
                    i + 1
                };

                let p1 = self.points[i].get_position();
                let p2 = self.points[next_idx].get_position();
                let dist = p1.squared_distance(&p2);

                if dist > max_dist {
                    max_dist = dist;
                    insert_index = i + 1;
                    new_point = self.points[i].interpolate(&self.points[next_idx], 0.5);
                }
            }

            if max_dist < 0.0 {
                let last = self.points.last().unwrap().clone();
                self.points.push(last);
            } else {
                if insert_index == self.points.len() {
                    self.points.push(new_point);
                } else {
                    self.points.insert(insert_index, new_point);
                }
            }
        }

        while self.points.len() > target_count {
            let mut min_dist = f32::MAX;
            let mut merge_index = 0;

            for i in 0..self.points.len() {
                let next_idx = if i + 1 == self.points.len() {
                    if self.closed {
                        0
                    } else {
                        break;
                    }
                } else {
                    i + 1
                };

                let p1 = self.points[i].get_position();
                let p2 = self.points[next_idx].get_position();
                let dist = p1.squared_distance(&p2);

                if dist < min_dist {
                    min_dist = dist;
                    merge_index = i;
                }
            }

            if min_dist == f32::MAX {
                self.points.pop();
            } else {
                let next_idx = if merge_index + 1 == self.points.len() {
                    0
                } else {
                    merge_index + 1
                };
                let merged_point =
                    self.points[merge_index].interpolate(&self.points[next_idx], 0.5);

                self.points[merge_index] = merged_point;
                if next_idx == 0 {
                    self.points.remove(self.points.len() - 1);
                } else {
                    self.points.remove(next_idx);
                }
            }
        }
    }
}
