//! Pipeline wgpu dédié à la zone optique.
//!
//! Garanties (vérifiées par les tests hors écran et par `selftest` sur l'écran réel) :
//!
//! * le canvas sRGB 8 bits produit par `vorqalux_tx::p0::Modulator::srgb8` est envoyé tel quel
//!   dans une texture `R8Uint` (entiers : aucune conversion, aucun échantillonneur, aucun
//!   filtrage) ;
//! * le shader lit le texel par `textureLoad` à la coordonnée entière
//!   `(pixel − décalage) / échelle` (plus proche voisin exact, aucune interpolation) et écrit
//!   `v / 255` dans une cible **non sRGB** (`Bgra8Unorm` / `Rgba8Unorm`) : la conversion
//!   flottant → UNORM restitue exactement l'octet `v`, sans second gamma ;
//! * hors du canvas, le fond vaut l'octet `NEUTRAL_FILL_SRGB8` (0,5 linéaire) ;
//! * pas de MSAA, pas de mélange (blend), pas de dithering.

use vorqalux_tx::p0::{ScreenLayout, CANVAS_H, CANVAS_W, NEUTRAL_FILL_SRGB8};

const SHADER: &str = r#"
struct Params {
    offset: vec2<u32>,
    scale: u32,
    fill: u32,
    canvas: vec2<u32>,
    pad: vec2<u32>,
};

@group(0) @binding(0) var canvas_tex: texture_2d<u32>;
@group(0) @binding(1) var<uniform> p: Params;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // Triangle couvrant tout l'écran : (-1,-1), (3,-1), (-1,3).
    let x = f32((i << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(i & 2u) * 2.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    // Centre de pixel en (x + 0,5, y + 0,5) : floor donne l'indice entier du pixel.
    let px = vec2<u32>(floor(pos.xy));
    var v: u32 = p.fill;
    if (px.x >= p.offset.x && px.y >= p.offset.y) {
        let c = (px - p.offset) / vec2<u32>(p.scale, p.scale);
        if (c.x < p.canvas.x && c.y < p.canvas.y) {
            v = textureLoad(canvas_tex, vec2<i32>(c), 0).r;
        }
    }
    let f = f32(v) / 255.0;
    return vec4<f32>(f, f, f, 1.0);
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

/// Ressources GPU de la zone optique.
pub struct OpticalPipeline {
    pipeline: wgpu::RenderPipeline,
    texture: wgpu::Texture,
    params: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl OpticalPipeline {
    pub fn new(device: &wgpu::Device, target: wgpu::TextureFormat) -> OpticalPipeline {
        assert!(!target.is_srgb(), "cible sRGB refusée : double gamma");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vq-optical"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("vq-canvas-srgb8"),
            size: wgpu::Extent3d {
                width: CANVAS_W,
                height: CANVAS_H,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vq-optical-params"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vq-optical-bgl"),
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
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("vq-optical-bg"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("vq-optical-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vq-optical"),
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
        OpticalPipeline {
            pipeline,
            texture,
            params,
            bind_group,
        }
    }

    /// Placement entier (décalage, échelle) du canvas.
    pub fn set_layout(&self, queue: &wgpu::Queue, layout: &ScreenLayout) {
        let words: [u32; 8] = [
            layout.offset_x,
            layout.offset_y,
            layout.scale,
            u32::from(NEUTRAL_FILL_SRGB8),
            layout.canvas_w,
            layout.canvas_h,
            0,
            0,
        ];
        let mut bytes = [0u8; 32];
        for (dst, w) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(words) {
            dst.copy_from_slice(&w.to_le_bytes());
        }
        queue.write_buffer(&self.params, 0, &bytes);
    }

    /// Envoie le canvas sRGB 8 bits (416 × 224 octets) tel quel.
    pub fn upload(&self, queue: &wgpu::Queue, srgb8: &[u8]) {
        debug_assert_eq!(srgb8.len(), (CANVAS_W * CANVAS_H) as usize);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            srgb8,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(CANVAS_W),
                rows_per_image: Some(CANVAS_H),
            },
            wgpu::Extent3d {
                width: CANVAS_W,
                height: CANVAS_H,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Dessine tout l'écran (canvas + fond) dans la passe courante.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// Rend un canvas sur une cible hors écran `layout.screen_w × screen_h` et relit les pixels
/// (format de la cible, 4 octets par pixel, lignes compactes). Sert aux tests d'exactitude.
#[cfg(test)]
pub fn render_offscreen(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    layout: &ScreenLayout,
    srgb8: &[u8],
) -> Vec<u8> {
    let (w, h) = (layout.screen_w, layout.screen_h);
    let optical = OpticalPipeline::new(device, format);
    optical.set_layout(queue, layout);
    optical.upload(queue, srgb8);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("vq-offscreen"),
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
        label: Some("vq-readback"),
        size: u64::from(padded) * u64::from(h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder =
        device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("vq-offscreen"),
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
        optical.draw(&mut pass);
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use vorqalux_tx::p0::{FrameState, Lane, Modulator};

    /// Variable d'environnement qui autorise les essais de rendu à SAUTER (NOT RUN) faute de carte
    /// graphique ; sans elle, l'absence de carte les fait ÉCHOUER (même règle que
    /// `VQ_CAPI_SANS_COMPILATEUR` pour le compilateur C : jamais vert en silence).
    const SKIP_ENV: &str = "VQ_SANS_CARTE_GRAPHIQUE";

    /// Tour d'un essai graphique, gardé jusqu'à la destruction de tout ce qu'il a créé.
    pub(crate) type Turn = std::sync::MutexGuard<'static, ()>;

    /// Attend que les autres essais graphiques aient fini. Sous Linux, deux instances graphiques
    /// créées ou détruites en même temps, quand le système déclare plusieurs pilotes Vulkan, font
    /// tomber le binaire d'essai par moments (IND-I2-52). L'application n'en crée qu'une (`App::new`).
    pub(crate) fn turn() -> Turn {
        static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        // Un essai en échec n'empêche pas les suivants.
        TURN.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Carte graphique de l'essai `test`, sans fenêtre, par le moteur du système
    /// ([`crate::system::GRAPHICS`]). Aucune n'est utilisable : échec, ou `None` si [`SKIP_ENV`] est
    /// posée. Dans tous les cas une ligne « essai graphique … » le dit sur la sortie d'erreur,
    /// écrite sans `eprintln!` pour que cargo ne la retienne pas quand l'essai passe :
    /// `tools/ci.sh` la relit et porte au bilan la carte employée, ou NOT RUN.
    /// Le tour ([`turn`]) vient en premier : à garder sous un nom, il est rendu en dernier.
    pub(crate) fn device(test: &str) -> Option<(Turn, wgpu::Device, wgpu::Queue)> {
        use std::io::Write;
        let turn = turn();
        let backends = crate::system::GRAPHICS;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::None,
            ..Default::default()
        }))
        .ok();
        let found = adapter.and_then(|a| {
            let info = a.get_info();
            pollster::block_on(a.request_device(&wgpu::DeviceDescriptor::default()))
                .ok()
                .map(|dq| (dq, info))
        });
        let line = match &found {
            Some((_, i)) => format!("{} ({:?}, {:?})", i.name, i.backend, i.device_type),
            None => format!("NOT RUN, aucune carte utilisable par {backends:?}"),
        };
        let line = format!("essai graphique {test} : {line}\n");
        let _ = std::io::stderr().write_all(line.as_bytes());
        assert!(
            found.is_some() || std::env::var_os(SKIP_ENV).is_some(),
            "{} (poser {SKIP_ENV}=1 pour sauter, NOT RUN)",
            line.trim_end()
        );
        // Avant de rendre le tour : sans carte utilisable, il l'est à la ligne suivante.
        drop(instance);
        found.map(|((device, queue), _)| (turn, device, queue))
    }

    fn random_state(seed: u64) -> FrameState {
        let mut s = FrameState::inactive();
        let mut x = seed;
        for tile in 0..18 {
            for lane in Lane::ALL {
                let mut w = [0u8; 96];
                for b in w.iter_mut() {
                    x = x
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    *b = (x >> 56) as u8;
                }
                s.set(tile, lane, Some(w));
            }
        }
        s
    }

    /// Le rendu GPU hors écran est identique, octet pour octet, au placement CPU de vq-phy.
    #[test]
    fn offscreen_matches_cpu_blit_exactly() {
        let Some((_turn, device, queue)) = device("offscreen_matches_cpu_blit_exactly") else {
            return;
        };
        for (w, h, scale) in [
            (3200u32, 2000u32, 7u32),
            (1920, 1080, 4),
            (1920, 1080, 3),
            (1000, 700, 2),
        ] {
            let layout = ScreenLayout::with_scale(CANVAS_W, CANVAS_H, w, h, scale).unwrap();
            let mut m = Modulator::new();
            m.render(&random_state(u64::from(w) * 31 + u64::from(scale)));
            let mut expected = vec![0u8; layout.rgba_len().unwrap()];
            m.write_rgba(&layout, &mut expected).unwrap();
            for format in TARGET_FORMATS {
                let got = render_offscreen(&device, &queue, format, &layout, m.srgb8());
                assert_eq!(got.len(), expected.len());
                let mut diffs = 0usize;
                for (i, (g, e)) in got
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(expected.as_chunks::<4>().0)
                    .enumerate()
                {
                    // BGRA ou RGBA : gris, donc R = G = B ; alpha 255.
                    if g[0] != e[0] || g[1] != e[1] || g[2] != e[2] || g[3] != 255 {
                        if diffs < 5 {
                            eprintln!(
                                "({}, {}) : {:?} au lieu de {:?}",
                                i as u32 % w,
                                i as u32 / w,
                                g,
                                e
                            );
                        }
                        diffs += 1;
                    }
                }
                assert_eq!(diffs, 0, "{w}x{h} échelle {scale} {format:?}");
            }
        }
    }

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
