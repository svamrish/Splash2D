use std::ops;

use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub color: [f32; 4],
    pub uv: [f32; 2],
    pub shape_index: u32,
}

unsafe impl bytemuck::Pod for Vertex {}
unsafe impl bytemuck::Zeroable for Vertex {}

impl Vertex {
    pub fn new(position: [f32; 3], color: [f32; 4], uv: [f32; 2]) -> Self {
        Vertex {
            position,
            color,
            uv,
            shape_index: 0,
        }
    }

    pub fn desc<'a>() -> wgpu::VertexBufferLayout<'a> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 3]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 3]>() + std::mem::size_of::<[f32; 4]>())
                        as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 3]>()
                        + std::mem::size_of::<[f32; 4]>()
                        + std::mem::size_of::<[f32; 2]>())
                        as wgpu::BufferAddress,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Uint32,
                },
            ],
        }
    }

    pub fn dot(&self, other: &Vertex) -> f32 {
        self.position[0] * other.position[0]
            + self.position[1] * other.position[1]
            + self.position[2] * other.position[2]
    }

    pub fn squared_distance(&self, other: Option<&Vertex>) -> f32 {
        match other {
            Some(other) => {
                (self.position[0] - other.position[0]).powi(2)
                    + (self.position[1] - other.position[1]).powi(2)
                    + (self.position[2] - other.position[2]).powi(2)
            }
            None => self.position[0].powi(2) + self.position[1].powi(2) + self.position[2].powi(2),
        }
    }

    pub fn distance(&self, other: &Vertex) -> f32 {
        self.squared_distance(Some(other)).sqrt()
    }

    pub fn squared_length(&self) -> f32 {
        self.squared_distance(None)
    }

    pub fn length(&self) -> f32 {
        self.squared_length().sqrt()
    }

    pub fn perpendicular(&self) -> Vertex {
        Vertex {
            position: [-self.position[1], self.position[0], self.position[2]],
            color: self.color,
            uv: self.uv,
            shape_index: self.shape_index,
        }
    }

    pub fn normalize(&self) -> Vertex {
        *self / self.length()
    }
}

impl Default for Vertex {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            color: [0.0, 0.0, 0.0, 0.0],
            uv: [0.0, 0.0],
            shape_index: 0,
        }
    }
}

impl ops::Sub<Vertex> for Vertex {
    type Output = Vertex;

    fn sub(self, other: Vertex) -> Vertex {
        Vertex {
            position: [
                self.position[0] - other.position[0],
                self.position[1] - other.position[1],
                self.position[2] - other.position[2],
            ],
            color: self.color,
            uv: self.uv,
            shape_index: self.shape_index,
        }
    }
}

impl ops::Add<Vertex> for Vertex {
    type Output = Vertex;

    fn add(self, other: Vertex) -> Vertex {
        Vertex {
            position: [
                self.position[0] + other.position[0],
                self.position[1] + other.position[1],
                self.position[2] + other.position[2],
            ],
            color: self.color,
            uv: self.uv,
            shape_index: self.shape_index,
        }
    }
}

impl ops::Mul<f32> for Vertex {
    type Output = Vertex;

    fn mul(self, scalar: f32) -> Vertex {
        Vertex {
            position: [
                self.position[0] * scalar,
                self.position[1] * scalar,
                self.position[2] * scalar,
            ],
            color: self.color,
            uv: self.uv,
            shape_index: self.shape_index,
        }
    }
}

impl ops::Div<f32> for Vertex {
    type Output = Vertex;

    fn div(self, scalar: f32) -> Vertex {
        Vertex {
            position: [
                self.position[0] / scalar,
                self.position[1] / scalar,
                self.position[2] / scalar,
            ],
            color: self.color,
            uv: self.uv,
            shape_index: self.shape_index,
        }
    }
}

pub(crate) fn create_vertex_buffer(
    name: &str,
    vertices: &[Vertex],
    device: &wgpu::Device,
) -> wgpu::Buffer {
    let label = format!("{} - Vertex Buffer", name);
    let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(&label),
        contents: bytemuck::cast_slice(vertices),
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
    });
    vertex_buffer
}
