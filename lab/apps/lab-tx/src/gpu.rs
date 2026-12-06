//! Pipeline wgpu exact de l'émetteur du labo.
//!
//! Chaque état est rendu sur le CPU par le cœur (`vq_lab_core::render::FrameRenderer`) à la
//! résolution EXACTE de la cible, puis copié tel quel dans une texture entière :
//!
//! * état « gris » (condition `luma`, étalonnages compris) : un octet par pixel, texture
//!   `R8Uint` (4 fois moins d'octets à transférer) ; le shader écrit `(v, v, v) / 255` ;
//! * état « couleur » (`rgb`, `r`, `g`, `b`) : texture `Rgba8Uint`, le shader écrit
//!   `(r, g, b) / 255`.
//!
//! Le shader lit le texel par `textureLoad` à la coordonnée entière du pixel (aucun
//! échantillonneur, aucun filtrage, aucune mise à l'échelle) et écrit dans une cible **non
//! sRGB** (`Bgra8Unorm` / `Rgba8Unorm`) : la conversion flottant → UNORM restitue exactement
//! l'octet, sans second gamma ; pas de mélange, pas de MSAA, pas de dithering. L'exactitude est
//! vérifiée hors écran, octet pour octet, contre le rendu logiciel du cœur (`verify`, tests).
//!
//! Les textures forment un anneau de « tranches » : le thread de préparation écrit l'état
//! suivant dans une tranche libre (`Queue::write_texture`, exécuté avant la soumission
//! suivante), le thread de présentation dessine la tranche courante et rend l'ancienne.

use std::sync::Arc;

const SHADER: &str = r#"
// R8Uint (gris) ou Rgba8Uint (couleur) selon le pipeline.
@group(0) @binding(0) var frame_tex: texture_2d<u32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // Triangle couvrant toute la cible : (-1,-1), (3,-1), (-1,3).
    let x = f32((i << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(i & 2u) * 2.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_gray(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    // Centre de pixel en (x + 0,5, y + 0,5) : floor donne l'indice entier du pixel.
    let v = textureLoad(frame_tex, vec2<i32>(floor(pos.xy)), 0).r;
    let f = f32(v) / 255.0;
    return vec4<f32>(f, f, f, 1.0);
}

@fragment
fn fs_color(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(frame_tex, vec2<i32>(floor(pos.xy)), 0);
    return vec4<f32>(f32(c.r) / 255.0, f32(c.g) / 255.0, f32(c.b) / 255.0, 1.0);
}
"#;

/// Formats de cible acceptés, par ordre de préférence. Jamais de format `*Srgb`.
pub const TARGET_FORMATS: [wgpu::TextureFormat; 2] = [
    wgpu::TextureFormat::Bgra8Unorm,
    wgpu::TextureFormat::Rgba8Unorm,
];

/// Premier format non sRGB 8 bits proposé par la surface.
pub fn choose_target_format(formats: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
    TARGET_FORMATS.into_iter().find(|f| formats.contains(f))
}

/// Nature d'une image préparée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameKind {
    /// Un octet par pixel (R = V = B).
    Gray,
    /// R, V, B, A (alpha ignoré).
    Color,
}

impl FrameKind {
    pub fn bytes_per_pixel(self) -> usize {
        match self {
            FrameKind::Gray => 1,
            FrameKind::Color => 4,
        }
    }
}

/// Textures d'une tranche de l'anneau (partagées entre préparation et présentation).
pub struct SlotTextures {
    pub gray: Option<wgpu::Texture>,
    pub color: Option<wgpu::Texture>,
}

/// Anneau de textures, partageable entre threads (`Arc`).
pub struct TextureRing {
    pub width: u32,
    pub height: u32,
    pub slots: Vec<SlotTextures>,
}

impl TextureRing {
    /// Écrit une image préparée dans la tranche `slot` (exécuté par le GPU avant la soumission
    /// suivante sur la file).
    pub fn upload(
        &self,
        queue: &wgpu::Queue,
        slot: usize,
        kind: FrameKind,
        data: &[u8],
    ) -> Result<(), String> {
        let s = self
            .slots
            .get(slot)
            .ok_or_else(|| format!("tranche {slot} inexistante"))?;
        let tex = match kind {
            FrameKind::Gray => s.gray.as_ref(),
            FrameKind::Color => s.color.as_ref(),
        }
        .ok_or_else(|| format!("tranche {slot} sans texture {kind:?}"))?;
        let bpp = kind.bytes_per_pixel() as u32;
        let expected = self.width as usize * self.height as usize * bpp as usize;
        if data.len() != expected {
            return Err(format!(
                "image de {} octets, {expected} attendus",
                data.len()
            ));
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.width * bpp),
                rows_per_image: Some(self.height),
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        Ok(())
    }
}

/// Pipelines et groupes de liaison de l'anneau.
pub struct LabGpu {
    pub ring: Arc<TextureRing>,
    gray_pipeline: wgpu::RenderPipeline,
    color_pipeline: wgpu::RenderPipeline,
    gray_groups: Vec<Option<wgpu::BindGroup>>,
    color_groups: Vec<Option<wgpu::BindGroup>>,
}

fn make_texture(
    device: &wgpu::Device,
    w: u32,
    h: u32,
    format: wgpu::TextureFormat,
    label: &str,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

impl LabGpu {
    /// Crée `slots` tranches de `width × height` (textures grises et/ou couleur selon les
    /// besoins de la liste de lecture) et les deux pipelines pour la cible `target`.
    pub fn new(
        device: &wgpu::Device,
        target: wgpu::TextureFormat,
        width: u32,
        height: u32,
        slots: usize,
        need_gray: bool,
        need_color: bool,
    ) -> LabGpu {
        assert!(!target.is_srgb(), "cible sRGB refusée : double gamma");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vq-lab-tx"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vq-lab-tx-bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("vq-lab-tx-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let gray_pipeline = pipeline("fs_gray");
        let color_pipeline = pipeline("fs_color");
        let group = |tex: &wgpu::Texture| {
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("vq-lab-tx-bg"),
                layout: &layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                }],
            })
        };
        let mut ring_slots = Vec::with_capacity(slots);
        let mut gray_groups = Vec::with_capacity(slots);
        let mut color_groups = Vec::with_capacity(slots);
        for i in 0..slots {
            let gray = need_gray.then(|| {
                make_texture(
                    device,
                    width,
                    height,
                    wgpu::TextureFormat::R8Uint,
                    &format!("vq-lab-tx-gray-{i}"),
                )
            });
            let color = need_color.then(|| {
                make_texture(
                    device,
                    width,
                    height,
                    wgpu::TextureFormat::Rgba8Uint,
                    &format!("vq-lab-tx-color-{i}"),
                )
            });
            gray_groups.push(gray.as_ref().map(group));
            color_groups.push(color.as_ref().map(group));
            ring_slots.push(SlotTextures { gray, color });
        }
        LabGpu {
            ring: Arc::new(TextureRing {
                width,
                height,
                slots: ring_slots,
            }),
            gray_pipeline,
            color_pipeline,
            gray_groups,
            color_groups,
        }
    }

    /// Dessine toute la cible depuis la tranche `slot`.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, slot: usize, kind: FrameKind) {
        let (pipeline, group) = match kind {
            FrameKind::Gray => (&self.gray_pipeline, &self.gray_groups[slot]),
            FrameKind::Color => (&self.color_pipeline, &self.color_groups[slot]),
        };
        let group = group.as_ref().expect("tranche sans texture de ce type");
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Encode le dessin de la tranche `slot` dans la vue `view`.
    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        slot: usize,
        kind: FrameKind,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("vq-lab-tx-frame"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    // Rouge : un pixel non réécrit serait visible à la vérification.
                    load: wgpu::LoadOp::Clear(wgpu::Color::RED),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.draw(&mut pass, slot, kind);
    }
}

/// Cible hors écran de la taille de l'anneau, avec relecture (vérification et banc).
pub struct OffscreenTarget {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    readback: wgpu::Buffer,
    width: u32,
    height: u32,
    padded_row: u32,
}

impl OffscreenTarget {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> OffscreenTarget {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("vq-lab-tx-offscreen"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let row = width * 4;
        let padded_row =
            row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vq-lab-tx-readback"),
            size: u64::from(padded_row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        OffscreenTarget {
            texture,
            view,
            readback,
            width,
            height,
            padded_row,
        }
    }

    /// Dessine la tranche et soumet ; si `read`, copie aussi la cible vers le tampon de
    /// relecture.
    pub fn draw(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        gpu: &LabGpu,
        slot: usize,
        kind: FrameKind,
        read: bool,
    ) {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("vq-lab-tx-offscreen"),
        });
        gpu.encode(&mut encoder, &self.view, slot, kind);
        if read {
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &self.readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(self.padded_row),
                        rows_per_image: Some(self.height),
                    },
                },
                wgpu::Extent3d {
                    width: self.width,
                    height: self.height,
                    depth_or_array_layers: 1,
                },
            );
        }
        queue.submit([encoder.finish()]);
    }

    /// Relit la dernière image copiée (4 octets par pixel dans l'ordre du format, lignes
    /// compactes). Bloque jusqu'à la fin du travail GPU.
    pub fn read(&self, device: &wgpu::Device) -> Result<Vec<u8>, String> {
        let slice = self.readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| format!("attente GPU : {e}"))?;
        let row = (self.width * 4) as usize;
        let mut out = Vec::with_capacity(row * self.height as usize);
        {
            let data = slice
                .get_mapped_range()
                .map_err(|e| format!("lecture du tampon GPU : {e:?}"))?;
            for y in 0..self.height as usize {
                let start = y * self.padded_row as usize;
                out.extend_from_slice(&data[start..start + row]);
            }
        }
        self.readback.unmap();
        Ok(out)
    }
}

/// Adaptateurs DX12 disponibles.
pub fn dx12_instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

/// Périphérique et file sur un adaptateur, avec capture des erreurs non traitées.
pub fn open_device(
    adapter: &wgpu::Adapter,
    label: &str,
) -> Result<(wgpu::Device, wgpu::Queue, ErrorSlot), String> {
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some(label),
        ..Default::default()
    }))
    .map_err(|e| format!("périphérique graphique : {e}"))?;
    let slot = ErrorSlot::default();
    let s = slot.clone();
    device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| s.set(e.to_string())));
    Ok((device, queue, slot))
}

/// Première erreur wgpu non capturée (les erreurs de validation paniquent sinon).
#[derive(Clone, Default)]
pub struct ErrorSlot(Arc<std::sync::Mutex<Option<String>>>);

impl ErrorSlot {
    fn set(&self, msg: String) {
        let mut s = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if s.is_none() {
            *s = Some(msg);
        }
    }

    pub fn take(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_format_never_srgb() {
        use wgpu::TextureFormat as F;
        assert_eq!(
            choose_target_format(&[F::Bgra8UnormSrgb, F::Bgra8Unorm]),
            Some(F::Bgra8Unorm)
        );
        assert_eq!(
            choose_target_format(&[F::Rgba8UnormSrgb, F::Rgba8Unorm]),
            Some(F::Rgba8Unorm)
        );
        assert_eq!(
            choose_target_format(&[F::Bgra8UnormSrgb, F::Rgba16Float]),
            None
        );
    }
}
