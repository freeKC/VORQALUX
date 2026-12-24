//! Pipeline wgpu du profil rapide FF1 (ADR 0012, lot L5) : image luma à la RÉSOLUTION NATIVE de
//! l'écran, échelle 1 (pixel d'écran = texel), sans échantillonneur ni filtrage ni mise à
//! l'échelle. Chemin séparé de celui de P0 (`gpu.rs`, canevas 416 × 224 agrandi), qui n'est pas
//! modifié.
//!
//! Conversion luma → valeur affichée : IDENTIQUE à celle de `lab-tx` pour ses conditions
//! binaires (`research/lab/apps/lab-tx/src/gpu.rs`, `research/lab/docs/EMETTEUR.md` §3) : l'octet de la texture
//! `R8Uint` est lu par `textureLoad` à la coordonnée entière du pixel, et le shader écrit
//! `(v, v, v) / 255` dans une cible **non sRGB** (`Bgra8Unorm`, sinon `Rgba8Unorm`) : la
//! conversion flottant → UNORM restitue exactement l'octet `v` (code sRGB, aucun second gamma).
//! Niveaux FF1 : noir 0, blanc 255 (cellules, pilotes, bandeaux, règles, marqueurs), fond 188
//! (`vorqalux_tx::ff1::BACKGROUND`, comme lab-frame v2). Pas de MSAA, pas de mélange, pas de
//! dithering. HDR NON GÉRÉ : avec la « couleur avancée » active, Windows convertit l'image SDR et
//! les niveaux affichés ne sont plus ces octets (avertissement ; le profil exige HDR coupé).
//!
//! Deux textures (« emplacements ») : l'état suivant est écrit dans l'emplacement libre pendant
//! la tenue de l'état affiché, et sa copie GPU est soumise aussitôt (leçon de la séance 1 de
//! `lab-tx`, §7 bis : `write_texture` ne part qu'avec la soumission suivante) ; le changement
//! d'état ne coûte alors qu'un changement de groupe de liaison.

const SHADER: &str = r#"
@group(0) @binding(0) var luma_tex: texture_2d<u32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // Triangle couvrant tout l'écran : (-1,-1), (3,-1), (-1,3).
    let x = f32((i << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(i & 2u) * 2.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    // Centre de pixel en (x + 0,5, y + 0,5) : floor donne l'indice entier du pixel ; texture
    // et cible ont exactement la même taille (échelle 1).
    let v = textureLoad(luma_tex, vec2<i32>(floor(pos.xy)), 0).r;
    let f = f32(v) / 255.0;
    return vec4<f32>(f, f, f, 1.0);
}
"#;

/// Ressources GPU de l'image FF1 (deux emplacements).
pub struct LumaPipeline {
    pipeline: wgpu::RenderPipeline,
    textures: [wgpu::Texture; 2],
    groups: [wgpu::BindGroup; 2],
    width: u32,
    height: u32,
}

impl LumaPipeline {
    /// Pipeline pour une cible `target` (non sRGB) de `width × height` pixels.
    pub fn new(
        device: &wgpu::Device,
        target: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> LumaPipeline {
        assert!(!target.is_srgb(), "cible sRGB refusée : double gamma");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vq-ff1"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vq-ff1-bgl"),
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
        let make = |i: usize| {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(if i == 0 {
                    "vq-ff1-luma-0"
                } else {
                    "vq-ff1-luma-1"
                }),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Uint,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = t.create_view(&wgpu::TextureViewDescriptor::default());
            let g = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("vq-ff1-bg"),
                layout: &layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                }],
            });
            (t, g)
        };
        let (t0, g0) = make(0);
        let (t1, g1) = make(1);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("vq-ff1-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vq-ff1"),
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
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        LumaPipeline {
            pipeline,
            textures: [t0, t1],
            groups: [g0, g1],
            width,
            height,
        }
    }

    /// Écrit l'image luma (`width × height` octets, lignes compactes) dans l'emplacement `slot`
    /// et soumet aussitôt la copie (soumission vide).
    pub fn upload(&self, queue: &wgpu::Queue, slot: usize, luma: &[u8]) {
        assert_eq!(
            luma.len(),
            self.width as usize * self.height as usize,
            "image luma de taille fausse"
        );
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.textures[slot & 1],
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            luma,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.width),
                rows_per_image: Some(self.height),
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([]);
    }

    /// Dessine tout l'écran depuis l'emplacement `slot`.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, slot: usize) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.groups[slot & 1], &[]);
        pass.draw(0..3, 0..1);
    }
}

/// Shader de la trame PLACÉE (fenêtre redimensionnable) : même lecture entière, même
/// conversion, l'indice du texel est la position du pixel moins le coin de la trame ; le
/// rectangle de découpe limite le dessin à la trame (le reste garde le fond effacé, noir).
const SHADER_PLACED: &str = r#"
@group(0) @binding(0) var luma_tex: texture_2d<u32>;
@group(0) @binding(1) var<uniform> origin: vec4<u32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(i & 2u) * 2.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy)) - vec2<i32>(origin.xy);
    let v = textureLoad(luma_tex, p, 0).r;
    let f = f32(v) / 255.0;
    return vec4<f32>(f, f, f, 1.0);
}
"#;

/// Image FF1 de `width × height` placée au pixel près en `origin` dans une cible plus grande
/// (zone cliente d'une fenêtre) : 1 texel = 1 pixel de la cible, sans échantillonneur, sans
/// filtrage ni mise à l'échelle ; deux emplacements comme [`LumaPipeline`]. Chemin propre à
/// la fenêtre redimensionnable ; le plein écran garde [`LumaPipeline`], inchangé.
pub struct PlacedLumaPipeline {
    pipeline: wgpu::RenderPipeline,
    textures: [wgpu::Texture; 2],
    groups: [wgpu::BindGroup; 2],
    _origin_buffer: wgpu::Buffer,
    width: u32,
    height: u32,
    origin: (u32, u32),
}

impl PlacedLumaPipeline {
    /// Trame `width × height` au coin `origin` d'une cible `target` (non sRGB).
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: wgpu::TextureFormat,
        width: u32,
        height: u32,
        origin: (u32, u32),
    ) -> PlacedLumaPipeline {
        assert!(!target.is_srgb(), "cible sRGB refusée : double gamma");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vq-ff1-placed"),
            source: wgpu::ShaderSource::Wgsl(SHADER_PLACED.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vq-ff1-placed-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let origin_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vq-ff1-origin"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut bytes = [0u8; 16];
        bytes[0..4].copy_from_slice(&origin.0.to_le_bytes());
        bytes[4..8].copy_from_slice(&origin.1.to_le_bytes());
        queue.write_buffer(&origin_buffer, 0, &bytes);
        let make = |i: usize| {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(if i == 0 {
                    "vq-ff1-placed-0"
                } else {
                    "vq-ff1-placed-1"
                }),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Uint,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = t.create_view(&wgpu::TextureViewDescriptor::default());
            let g = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("vq-ff1-placed-bg"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: origin_buffer.as_entire_binding(),
                    },
                ],
            });
            (t, g)
        };
        let (t0, g0) = make(0);
        let (t1, g1) = make(1);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("vq-ff1-placed-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vq-ff1-placed"),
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
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        PlacedLumaPipeline {
            pipeline,
            textures: [t0, t1],
            groups: [g0, g1],
            _origin_buffer: origin_buffer,
            width,
            height,
            origin,
        }
    }

    /// Écrit l'image luma (`width × height` octets) dans l'emplacement `slot` et soumet la
    /// copie.
    pub fn upload(&self, queue: &wgpu::Queue, slot: usize, luma: &[u8]) {
        assert_eq!(
            luma.len(),
            self.width as usize * self.height as usize,
            "image luma de taille fausse"
        );
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.textures[slot & 1],
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            luma,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.width),
                rows_per_image: Some(self.height),
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([]);
    }

    /// Dessine la trame de l'emplacement `slot` à son coin, découpée à sa taille ; la cible
    /// doit mesurer au moins `origin + taille` (zone cliente).
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, slot: usize) {
        pass.set_scissor_rect(self.origin.0, self.origin.1, self.width, self.height);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.groups[slot & 1], &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use vorqalux_tx::ff1::{Ff1Format, Ff1Geometry, Ff1Renderer};

    fn device() -> Option<(wgpu::Device, wgpu::Queue, String)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: crate::system::GRAPHICS,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::None,
            ..Default::default()
        }))
        .ok()?;
        let name = adapter.get_info().name;
        let (d, q) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
        Some((d, q, name))
    }

    /// Rendu hors écran (cible GPU, AUCUNE fenêtre) de l'emplacement `slot` et relecture.
    fn render_readback(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        p: &LumaPipeline,
        format: wgpu::TextureFormat,
        slot: usize,
    ) -> Vec<u8> {
        let (w, h) = (p.width, p.height);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("vq-ff1-offscreen"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let row = w * 4;
        let padded =
            row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vq-ff1-readback"),
            size: u64::from(padded) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("vq-ff1-offscreen"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::RED),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.draw(&mut pass, slot);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let data = slice.get_mapped_range().expect("lecture du tampon GPU");
        let mut out = Vec::with_capacity((row * h) as usize);
        for y in 0..h as usize {
            let start = y * padded as usize;
            out.extend_from_slice(&data[start..start + row as usize]);
        }
        drop(data);
        readback.unmap();
        out
    }

    /// Rendu hors écran (AUCUNE fenêtre) d'une cible `w × h` effacée en noir opaque, dessinée
    /// par `draw`, puis relue (RGBA ou BGRA, 4 octets par pixel, lignes compactes).
    fn render_target(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        w: u32,
        h: u32,
        draw: impl FnOnce(&mut wgpu::RenderPass<'_>),
    ) -> Vec<u8> {
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("vq-ff1-placed-offscreen"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let row = w * 4;
        let padded =
            row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vq-ff1-placed-readback"),
            size: u64::from(padded) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("vq-ff1-placed-offscreen"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            draw(&mut pass);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let data = slice.get_mapped_range().expect("lecture du tampon GPU");
        let mut out = Vec::with_capacity((row * h) as usize);
        for y in 0..h as usize {
            let start = y * padded as usize;
            out.extend_from_slice(&data[start..start + row as usize]);
        }
        drop(data);
        readback.unmap();
        out
    }

    /// Trame placée (fenêtre redimensionnable) : une vraie image FF1 de 1280 × 720 dessinée
    /// au coin (37, 21) d'une cible de 1354 × 768 ressort identique pixel pour pixel dans la
    /// trame (R = V = B = luma), et le reste de la cible garde le fond effacé (aucune mise à
    /// l'échelle, aucun débordement), dans les deux emplacements et les deux formats de cible.
    /// GPU sans fenêtre ; ignoré sans adaptateur DX12.
    #[test]
    fn placed_frame_is_exact_and_the_rest_stays_clear() {
        let Some((device, queue, name)) = device() else {
            eprintln!("aucun adaptateur DX12 : test ignoré");
            return;
        };
        eprintln!("adaptateur : {name}");
        let (fw, fh, ox, oy, tw, th) = (1280u32, 720u32, 37u32, 21u32, 1354u32, 768u32);
        let format = Ff1Format {
            width: fw as u16,
            height: fh as u16,
            module: 7,
            cell_px: 2,
            code: 1,
        };
        let geo = Arc::new(Ff1Geometry::new(format).unwrap());
        let cap = geo.capacity;
        let mut r = Ff1Renderer::new(geo.clone(), 0, *b"PLACED-T").unwrap();
        let plen = geo.payload_len();
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let payloads: Vec<Vec<u8>> = (0..cap.blocks)
            .map(|_| {
                (0..plen)
                    .map(|_| {
                        x ^= x << 13;
                        x ^= x >> 7;
                        x ^= x << 17;
                        x as u8
                    })
                    .collect()
            })
            .collect();
        let refs: Vec<&[u8]> = payloads.iter().map(Vec::as_slice).collect();
        let a = r.render_state(5, &refs).unwrap().to_vec();
        let b = r.render_state(6, &refs).unwrap().to_vec();
        assert_ne!(a, b);
        for target in crate::gpu::TARGET_FORMATS {
            let p = PlacedLumaPipeline::new(&device, &queue, target, fw, fh, (ox, oy));
            p.upload(&queue, 0, &a);
            p.upload(&queue, 1, &b);
            for (slot, want) in [(0usize, &a), (1, &b)] {
                let got = render_target(&device, &queue, target, tw, th, |pass| p.draw(pass, slot));
                let px = got.as_chunks::<4>().0;
                let mut inside = 0usize;
                let mut outside = 0usize;
                for y in 0..th {
                    for x in 0..tw {
                        let g = px[(y * tw + x) as usize];
                        let inner = x >= ox && x < ox + fw && y >= oy && y < oy + fh;
                        if inner {
                            let v = want[((y - oy) * fw + (x - ox)) as usize];
                            if g[0] != v || g[1] != v || g[2] != v || g[3] != 255 {
                                inside += 1;
                            }
                        } else if g != [0, 0, 0, 255] {
                            outside += 1;
                        }
                    }
                }
                assert_eq!((inside, outside), (0, 0), "{target:?} emplacement {slot}");
            }
        }
    }

    /// Une vraie image FF1 3200 × 2000 (code 1) passe par la texture R8Uint et le shader à
    /// l'échelle 1 et ressort identique, pixel pour pixel (R = V = B = luma, A = 255), dans les
    /// deux emplacements et les deux formats de cible. GPU sans fenêtre ; ignoré sans
    /// adaptateur DX12. Ne mesure ni la chaîne d'échange, ni le compositeur, ni l'écran.
    #[test]
    fn ff1_luma_reaches_the_target_exactly_at_native_resolution() {
        let Some((device, queue, name)) = device() else {
            eprintln!("aucun adaptateur DX12 : test ignoré");
            return;
        };
        eprintln!("adaptateur : {name}");
        let format = Ff1Format::default_for(3200, 2000);
        let format = Ff1Format { code: 1, ..format };
        let geo = Arc::new(Ff1Geometry::new(format).unwrap());
        let cap = geo.capacity;
        let mut r = Ff1Renderer::new(geo.clone(), 0, *b"L5-GPU-T").unwrap();
        let plen = geo.payload_len();
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let payloads: Vec<Vec<u8>> = (0..cap.blocks)
            .map(|_| {
                (0..plen)
                    .map(|_| {
                        x ^= x << 13;
                        x ^= x >> 7;
                        x ^= x << 17;
                        x as u8
                    })
                    .collect()
            })
            .collect();
        let refs: Vec<&[u8]> = payloads.iter().map(Vec::as_slice).collect();
        let a = r.render_state(77, &refs).unwrap().to_vec();
        let b = r.render_state(78, &refs).unwrap().to_vec();
        assert_ne!(a, b);
        for target in crate::gpu::TARGET_FORMATS {
            let p = LumaPipeline::new(&device, target, 3200, 2000);
            p.upload(&queue, 0, &a);
            p.upload(&queue, 1, &b);
            for (slot, want) in [(0usize, &a), (1, &b)] {
                let got = render_readback(&device, &queue, &p, target, slot);
                assert_eq!(got.len(), want.len() * 4);
                let diffs = got
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(want.iter())
                    .filter(|(g, &v)| g[0] != v || g[1] != v || g[2] != v || g[3] != 255)
                    .count();
                assert_eq!(diffs, 0, "{target:?} emplacement {slot}");
            }
        }
    }
}
