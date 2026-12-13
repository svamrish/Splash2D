use std::f32::consts::PI;

use crate::{
    engine::geometry::path::{Path, PathCommand},
    math::{coords::Extent, norm::n32},
};

pub fn get_path_segment_count_for_length(
    length: n32,
    min_segments: u32,
    px_per_segment: f32,
    extent: &Extent,
) -> u32 {
    let scaled_length = (length.scale_min(extent) / px_per_segment) as u32;
    scaled_length.max(min_segments)
}

pub fn get_path_segment_count(
    radius: n32,
    start_angle: f32,
    end_angle: f32,
    min_segments: u32,
    extent: &Extent,
) -> u32 {
    let delta_angle = (end_angle - start_angle).abs();
    if delta_angle == 0.0 {
        return min_segments;
    }
    let length = n32::from(delta_angle) * radius;
    get_path_segment_count_for_length(length, min_segments, 8.0, extent)
}

pub fn get_path_segment_count_for_circle(radius: n32, extent: &Extent) -> u32 {
    get_path_segment_count(radius, 0.0, 2.0 * PI, 4, extent)
}

pub fn get_subpaths(path_obj: &Path) -> Vec<Vec<(usize, &PathCommand)>> {
    let mut subpaths = Vec::new();
    let mut current_subpath = Vec::new();
    for (i, p) in path_obj.points.iter().enumerate() {
        if matches!(p, PathCommand::Move { .. }) && !current_subpath.is_empty() {
            subpaths.push(current_subpath);
            current_subpath = Vec::new();
        }
        current_subpath.push((i, p));
    }
    if !current_subpath.is_empty() {
        subpaths.push(current_subpath);
    }
    subpaths
}
