#![cfg(all(not(target_arch = "wasm32"), feature = "canvas"))]

use splash2d_core::{
    engine::{
        animation::transform::Transform,
        geometry::{
            group::Group,
            path::{Path, PathCommand},
            shape_primitive::ShapePrimitive,
            text::{Text, TextAlign},
        },
        material::PrincipledBsdf,
    },
    geometry::shapes::{arc::Arc, ellipse::Ellipse, line::Line, rect::Rectangle},
    gfx::color::Color,
    gfx::gradient::{LinearGradient, RadialGradient},
    math::{
        coords::{Extent, NormVector},
        norm::n32,
    },
    sys::viewport::Viewport,
};
use splash2d_web::engine::canvas::{
    command_context::{format_canvas_font, parse_css_font_spec, Canvas2DCommandBuilder},
    commands::Command,
    geometry::{
        compute_centered_affine_with_skew, compute_pivot_affine_with_skew, emit_shape_styles,
        is_identity_linear_transform_with_skew, CanvasShapeRenderContext, CanvasShapeTrait,
    },
    paint::{BlendMode, CanvasPaint, LineCap, LineJoin},
};

#[test]
fn test_command_builder_native_encoding_dedup_and_gradients() {
    let mut builder = Canvas2DCommandBuilder::new();

    builder.set_fill_style([1.0, 0.0, 0.0, 1.0]);
    let after_first_fill = builder.command_buffer.len();
    // Redundant fill is deduplicated
    builder.set_fill_style([1.0, 0.0, 0.0, 1.0]);
    assert_eq!(builder.command_buffer.len(), after_first_fill);

    // Typed state commands deduplicate cleanly
    builder.set_line_cap(LineCap::Round);
    let after_cap = builder.command_buffer.len();
    builder.set_line_cap(LineCap::Round);
    assert_eq!(builder.command_buffer.len(), after_cap);

    builder.set_line_join(LineJoin::Bevel);
    let after_join = builder.command_buffer.len();
    builder.set_line_join(LineJoin::Bevel);
    assert_eq!(builder.command_buffer.len(), after_join);

    builder.set_blend_mode(BlendMode::Multiply);
    let after_blend = builder.command_buffer.len();
    builder.set_blend_mode(BlendMode::Multiply);
    assert_eq!(builder.command_buffer.len(), after_blend);

    builder.clip();
    builder.set_line_dash(&[4.0, 2.0]);

    // Linear gradient fill must invalidate solid fill cache so subsequent identical solid fill emits
    let grad = LinearGradient::new([0.0, 0.0], [1.0, 1.0])
        .add_stop(0.0, Color::new_hex("#ff0000"))
        .add_stop(1.0, Color::new_hex("#0000ff"));
    builder.set_linear_gradient_fill(&grad, 10.0, 20.0, 100.0, 50.0);
    let before_re_fill = builder.command_buffer.len();
    builder.set_fill_style([1.0, 0.0, 0.0, 1.0]);
    assert!(builder.command_buffer.len() > before_re_fill);

    // Radial gradient fill emits opcode 43
    let rgrad = RadialGradient::new([0.5, 0.5], 0.5).add_stop(0.0, Color::new_hex("#ffffff"));
    let before_rad = builder.command_buffer.len();
    builder.set_radial_gradient_fill(&rgrad, 0.0, 0.0, 80.0, 80.0);
    assert_eq!(
        builder.command_buffer.as_slice()[before_rad] as u32,
        Command::SetRadialGradientFill as u32
    );

    // Sub-recording isolates buffer & state natively without disturbing main buffer
    let main_len = builder.command_buffer.len();
    builder.begin_sub_recording();
    builder.set_fill_style([1.0, 0.0, 0.0, 1.0]);
    let sub = builder.finish_sub_recording();
    assert!(!sub.is_empty());
    assert_eq!(builder.command_buffer.len(), main_len);
}

#[test]
fn test_parse_css_font_spec_and_format_canvas_font() {
    let generic = parse_css_font_spec("sans-serif");
    assert!(generic.is_generic);
    assert_eq!(format_canvas_font("sans-serif", 16), "16px sans-serif");
    assert_eq!(format_canvas_font("monospace", 14), "14px monospace");

    let hyphenated = parse_css_font_spec("/assets/fonts/IBM-Plex-Sans-Bold.ttf");
    assert!(!hyphenated.is_generic);
    assert_eq!(hyphenated.family, "IBM-Plex-Sans");
    assert_eq!(hyphenated.weight, "700");
    assert_eq!(hyphenated.style, "normal");
    assert_eq!(
        format_canvas_font("IBM-Plex-Sans-Bold.ttf", 18),
        "700 18px \"IBM-Plex-Sans\", sans-serif"
    );

    let semibold_italic = parse_css_font_spec("Inter-SemiBoldItalic.woff2");
    assert_eq!(semibold_italic.family, "Inter");
    assert_eq!(semibold_italic.weight, "600");
    assert_eq!(semibold_italic.style, "italic");
    assert_eq!(
        format_canvas_font("Inter-SemiBoldItalic.woff2", 20),
        "italic 600 20px \"Inter\", sans-serif"
    );

    let unknown_hyphen = parse_css_font_spec("SF-Pro-Display.otf");
    assert_eq!(unknown_hyphen.family, "SF-Pro-Display");
    assert_eq!(
        format_canvas_font("SF-Pro-Display.otf", 15),
        "15px \"SF-Pro-Display\", sans-serif"
    );
}

#[test]
fn test_skew_transform_math_and_unified_shape_rendering() {
    assert!(is_identity_linear_transform_with_skew(
        0.0, 1.0, 1.0, 0.0, 0.0
    ));
    assert!(!is_identity_linear_transform_with_skew(
        0.0, 1.0, 1.0, 0.25, 0.0
    ));

    let m = compute_centered_affine_with_skew(
        splash2d_core::math::coords::Vector::new(10.0, 20.0),
        0.0,
        1.0,
        1.0,
        std::f32::consts::FRAC_PI_4,
        0.0,
    );
    assert!((m[2] - 1.0).abs() < 1e-5);
    assert!((m[4] - 10.0).abs() < 1e-5);
    assert!((m[5] - 20.0).abs() < 1e-5);

    let mp = compute_pivot_affine_with_skew(
        splash2d_core::math::coords::Vector::new(50.0, 50.0),
        splash2d_core::math::coords::Vector::new(25.0, 25.0),
        0.0,
        1.0,
        1.0,
        0.5,
        0.0,
    );
    let mapped_x = mp[0] * 25.0 + mp[2] * 25.0 + mp[4];
    let mapped_y = mp[1] * 25.0 + mp[3] * 25.0 + mp[5];
    assert!((mapped_x - 50.0).abs() < 1e-4);
    assert!((mapped_y - 50.0).abs() < 1e-4);

    // Unified CanvasShapeTrait invocation across primitives natively
    let extent = Extent::new(1000.0, 600.0);
    let vp = Viewport::new(extent.width, extent.height);
    let mut builder = Canvas2DCommandBuilder::new();

    let rect = ShapePrimitive::Rectangle(
        Rectangle::new(vp.normalize_width(120.0), vp.normalize_height(60.0))
            .with_radius(vp.normalize_min(10.0)),
    );
    let tf = Transform {
        skew: NormVector::new(n32::from(0.2), n32::from(0.0)),
        ..Default::default()
    };
    let mat = PrincipledBsdf::glass(1.5, 0.0, 0.1);
    let rctx = CanvasShapeRenderContext::new(&extent).with_material(Some(mat));
    emit_shape_styles(&mut builder, &tf, &extent, &rect, true);
    rect.update_shape_commands(&mut builder, &tf, &NormVector::default(), &rctx);
    let stream = builder.command_buffer.as_slice();
    assert!(stream.contains(&(Command::Transform as u32 as f32)));
    assert!(stream.contains(&(Command::DrawMaterialSurface as u32 as f32)));

    // Gradient paint path on Rectangle
    let grad = CanvasPaint::LinearGradient(
        LinearGradient::new([0.0, 0.0], [1.0, 0.0]).add_stop(0.0, Color::new_hex("#112233")),
    );
    builder.clear();
    let rctx_grad = CanvasShapeRenderContext::new(&extent).with_paint(Some(&grad));
    rect.update_shape_commands(
        &mut builder,
        &Transform::default(),
        &NormVector::default(),
        &rctx_grad,
    );
    assert!(builder
        .command_buffer
        .as_slice()
        .contains(&(Command::SetLinearGradientFill as u32 as f32)));

    // Exercise Arc, Ellipse, Line, Path, Text, and Group under unified signature
    builder.clear();
    let arc = ShapePrimitive::Arc(Arc::new(vp.normalize_min(20.0), 0.0, 1.5));
    let ellipse = ShapePrimitive::Ellipse(Ellipse {
        radius: NormVector::new(vp.normalize_width(30.0), vp.normalize_height(15.0)),
    });
    let line = ShapePrimitive::Line(Line {
        start: NormVector::default(),
        end: NormVector::new(vp.normalize_width(50.0), vp.normalize_height(20.0)),
    });
    let path = ShapePrimitive::Path(Path {
        points: vec![
            PathCommand::Move {
                position: NormVector::default(),
            },
            PathCommand::Line {
                position: NormVector::new(vp.normalize_width(40.0), vp.normalize_height(40.0)),
                radius: n32::default(),
            },
        ],
        closed: false,
    });
    let text = ShapePrimitive::Text(Text::new(
        "P2".to_string(),
        16,
        "Inter-Bold.ttf".to_string(),
        None,
        None,
        Some(TextAlign::Center),
    ));

    let mut group = Group::new();
    let g_rect_id = group
        .entities
        .add(NormVector::default(), NormVector::default());
    let _ = g_rect_id;
    group
        .shapes
        .push(Some(std::rc::Rc::new(std::cell::RefCell::new(rect))));
    let group_prim = ShapePrimitive::Group(Box::new(group));

    let plain_ctx = CanvasShapeRenderContext::new(&extent);
    for shape in [&arc, &ellipse, &line, &path, &text, &group_prim] {
        emit_shape_styles(&mut builder, &Transform::default(), &extent, shape, false);
        shape.update_shape_commands(
            &mut builder,
            &Transform::default(),
            &NormVector::default(),
            &plain_ctx,
        );
    }
    assert!(!builder.command_buffer.is_empty());
}
