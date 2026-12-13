pub mod backdrop;
pub mod geometry;
pub mod shadow;
pub mod shape;
pub mod tessellation;
pub mod uniforms;
pub mod vertex;
pub mod wgpu_bind_group;
pub mod wgpu_context;
pub mod wgpu_geometry;
pub mod wgpu_pipeline;
pub mod wgpu_render;
pub mod wgpu_render_pass;
pub mod wgpu_text;
pub mod wgpu_transform;
pub mod wgpu_util;

pub use crate::tessellation::Tessellator;
pub use crate::wgpu_context::WgpuContext;
pub use crate::wgpu_geometry::GpuGeometryManager;
pub use crate::wgpu_transform::GpuTransformManager;

pub async fn get_gpu_context(
    surface_target: wgpu::SurfaceTarget<'static>,
    width: u32,
    height: u32,
) -> Option<WgpuContext> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::all(),
        ..Default::default()
    });

    let surface = instance.create_surface(surface_target).ok()?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        })
        .await
        .ok()?;

    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::empty(),
            required_limits: adapter.limits(),
            label: None,
            memory_hints: Default::default(),
            experimental_features: Default::default(),
            trace: wgpu::Trace::Off,
        })
        .await
        .ok()?;

    WgpuContext::init(surface, adapter, device, queue, width, height)
        .await
        .ok()
}
