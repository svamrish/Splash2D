use crate::engine::animation::{transform::Transform, tween::Tween};

pub fn get_tween_transform(tween: &Tween, time: u64) -> Option<Transform> {
    let (start, end) = tween.get_nearest_keyframes(time);

    let duration = end - start;

    let transform = if duration == 0 {
        tween.get_keyframe(end).transform
    } else {
        let progress = (time - start) as f32 / duration as f32;

        let start_keyframe = tween.get_keyframe(start);
        let end_keyframe = tween.get_keyframe(end);

        start_keyframe.transform.interpolate(
            &end_keyframe.transform,
            start_keyframe.easing,
            progress,
        )
    };
    Some(transform)
}

pub fn get_transform_at_progress(tween: &Tween, progress: f32) -> Option<Transform> {
    let start_time = tween.delay;
    let end_time = tween.delay + tween.get_duration();

    if progress >= 1.0 {
        return None;
    }

    let duration = end_time - start_time;

    let current_time = duration * progress as u64;

    get_tween_transform(tween, current_time)
}

pub fn get_transform_at_time(tween: &Tween, time: u64) -> Option<Transform> {
    let start_time = tween.delay;
    let end_time = tween.delay + tween.get_duration();

    if time >= end_time || time < start_time {
        return None;
    }

    get_tween_transform(tween, time)
}
