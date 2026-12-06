//! Fenêtre de contrôle : egui sur winit + wgpu (surface propre, non bloquante).
//!
//! Cette fenêtre n'affiche jamais de motif optique ; elle utilise le rendu standard d'egui
//! (cible non sRGB, conversions gérées par egui). La présentation n'attend pas la VSync
//! (`AutoNoVsync`) pour ne jamais retarder la boucle d'événements, d'où partent les
//! commandes Échap / pause vers le thread de diffusion.

use std::sync::Arc;
use std::time::Duration;

use winit::event::WindowEvent;
use winit::window::Window;

pub struct ControlWindow {
    pub window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pub egui: egui_winit::State,
    renderer: egui_wgpu::Renderer,
}

impl ControlWindow {
    pub fn new(instance: &wgpu::Instance, window: Arc<Window>) -> Result<ControlWindow, String> {
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| format!("surface de la fenêtre de contrôle : {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| format!("adaptateur graphique : {e}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("vq-tx-control"),
            ..Default::default()
        }))
        .map_err(|e| format!("périphérique graphique : {e}"))?;
        let caps = surface.get_capabilities(&adapter);
        let format = crate::gpu::choose_target_format(&caps.formats)
            .or_else(|| caps.formats.first().copied())
            .ok_or("surface sans format")?;
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoNoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
        };
        surface.configure(&device, &config);
        let ctx = egui::Context::default();
        ctx.set_visuals(egui::Visuals::dark());
        let max_side = device.limits().max_texture_dimension_2d as usize;
        let egui = egui_winit::State::new(
            ctx,
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(max_side),
        );
        let renderer =
            egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());
        Ok(ControlWindow {
            window,
            surface,
            device,
            queue,
            config,
            egui,
            renderer,
        })
    }

    pub fn ctx(&self) -> egui::Context {
        self.egui.egui_ctx().clone()
    }

    /// Transmet un événement à egui ; vrai si une nouvelle image est souhaitée.
    pub fn on_event(&mut self, event: &WindowEvent) -> bool {
        if let WindowEvent::Resized(size) = event {
            if size.width > 0 && size.height > 0 {
                self.config.width = size.width;
                self.config.height = size.height;
                self.surface.configure(&self.device, &self.config);
            }
        }
        self.egui.on_window_event(&self.window, event).repaint
    }

    /// Exécute l'interface et l'affiche. Retourne le délai avant la prochaine image souhaitée.
    pub fn frame(&mut self, run_ui: impl FnMut(&mut egui::Ui)) -> Duration {
        let raw = self.egui.take_egui_input(&self.window);
        let ctx = self.ctx();
        let mut out = ctx.run_ui(raw, run_ui);
        self.egui
            .handle_platform_output(&self.window, std::mem::take(&mut out.platform_output));
        let primitives = ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
        let delay = out
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or(Duration::from_secs(1), |v| v.repaint_delay);
        for (id, deltas) in out.textures_delta.set.drain() {
            for d in deltas {
                self.renderer
                    .update_texture(&self.device, &self.queue, id, &d);
            }
        }
        let frees: Vec<_> = out.textures_delta.free.drain().collect();
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point: out.pixels_per_point,
        };
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => Some(t),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                None
            }
            _ => None,
        };
        if let Some(frame) = frame {
            let view = frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("vq-tx-control"),
                });
            let extra = self.renderer.update_buffers(
                &self.device,
                &self.queue,
                &mut encoder,
                &primitives,
                &screen,
            );
            {
                let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("vq-tx-control"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.02,
                                g: 0.02,
                                b: 0.025,
                                a: 1.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                self.renderer
                    .render(&mut pass.forget_lifetime(), &primitives, &screen);
            }
            self.queue
                .submit(extra.into_iter().chain([encoder.finish()]));
            self.window.pre_present_notify();
            self.queue.present(frame);
        }
        for id in frees {
            self.renderer.free_texture(&id);
        }
        delay
    }
}
