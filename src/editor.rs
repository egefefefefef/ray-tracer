use eframe::egui;
use image::{ ImageFormat, RgbImage };
use ray_tracer::{
    render,
    Camera,
    Color,
    HittableList,
    Image,
    Material,
    Point,
    Quad,
    RenderConfig,
    Sphere,
    Texture,
    Vec3,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SurfaceKind {
    Matte,
    Metal,
    Glass,
}

impl SurfaceKind {
    fn label(self) -> &'static str {
        match self {
            Self::Matte => "Matte",
            Self::Metal => "Metal",
            Self::Glass => "Glass",
        }
    }
}

#[derive(Clone, Debug)]
struct EditableSphere {
    center: [f64; 3],
    radius: f64,
    color: [f32; 3],
    surface: SurfaceKind,
}

impl Default for EditableSphere {
    fn default() -> Self {
        Self {
            center: [0.0, 0.0, -1.0],
            radius: 0.5,
            color: [0.82, 0.24, 0.14],
            surface: SurfaceKind::Matte,
        }
    }
}

struct SceneEditor {
    objects: Vec<EditableSphere>,
    selected: Option<usize>,
    camera_from: [f64; 3],
    camera_to: [f64; 3],
    vertical_fov: f64,
    width: usize,
    height: usize,
    samples: usize,
    depth: u32,
    preview: Option<egui::TextureHandle>,
    rendered_image: Option<Image>,
    output_path: String,
    status: String,
}

impl Default for SceneEditor {
    fn default() -> Self {
        Self {
            objects: vec![EditableSphere::default()],
            selected: Some(0),
            camera_from: [3.0, 2.0, 5.0],
            camera_to: [0.0, 0.0, -1.0],
            vertical_fov: 35.0,
            width: 480,
            height: 270,
            samples: 6,
            depth: 8,
            preview: None,
            rendered_image: None,
            output_path: "render".to_owned(),
            status: "Измените сцену и нажмите «Рендер превью».".to_owned(),
        }
    }
}

impl SceneEditor {
    fn render_preview(&mut self, ctx: &egui::Context) {
        let aspect = (self.width as f64) / (self.height.max(1) as f64);
        let mut world = HittableList::new();
        world.add(
            Sphere::new(
                Point::new(0.0, -100.55, -1.0),
                100.0,
                Material::Lambertian(Texture::Checker {
                    scale: 2.5,
                    even: Box::new(Texture::Solid(Color::new(0.72, 0.72, 0.72))),
                    odd: Box::new(Texture::Solid(Color::new(0.2, 0.24, 0.3))),
                })
            )
        );
        for sphere in &self.objects {
            let color = Color::new(
                sphere.color[0] as f64,
                sphere.color[1] as f64,
                sphere.color[2] as f64
            );
            let material = match sphere.surface {
                SurfaceKind::Matte => Material::lambertian(color),
                SurfaceKind::Metal => Material::metal(color, 0.08),
                SurfaceKind::Glass => Material::Dielectric(1.5, Color::ONE),
            };
            world.add(
                Sphere::new(
                    Point::new(sphere.center[0], sphere.center[1], sphere.center[2]),
                    sphere.radius,
                    material
                )
            );
        }
        world.add(
            Quad::new(
                Point::new(-1.5, 3.5, -3.0),
                Vec3::new(3.0, 0.0, 0.0),
                Vec3::new(0.0, 0.0, 2.0),
                Material::DiffuseLight(Texture::Solid(Color::new(5.0, 4.7, 4.0)))
            )
        );

        let camera = Camera::new(
            Point::new(self.camera_from[0], self.camera_from[1], self.camera_from[2]),
            Point::new(self.camera_to[0], self.camera_to[1], self.camera_to[2]),
            Vec3::new(0.0, 1.0, 0.0),
            self.vertical_fov,
            aspect,
            0.0,
            1.0
        );
        let image = render(
            &(RenderConfig {
                width: self.width,
                height: self.height,
                samples: self.samples,
                max_depth: self.depth,
                seed: 42,
            }),
            &camera,
            &world,
            Color::new(0.04, 0.06, 0.1)
        );
        self.rendered_image = Some(image.clone());
        let mut rgb = Vec::with_capacity(self.width * self.height * 3);
        for color in &image.pixels {
            rgb.extend_from_slice(&color.to_rgb8());
        }
        let color_image = egui::ColorImage::from_rgb([self.width, self.height], &rgb);
        self.preview = Some(
            ctx.load_texture("scene-preview", color_image, egui::TextureOptions::LINEAR)
        );
        self.status =
            format!("Превью обновлено: {} × {}, {} сэмплов/пиксель", self.width, self.height, self.samples);
    }

    fn save_rendered(&mut self, extension: &str) {
        let format = if extension == "png" { ImageFormat::Png } else { ImageFormat::Jpeg };
        let Some(image) = &self.rendered_image else {
            self.status = "Сначала отрендерьте превью.".to_owned();
            return;
        };
        let mut path = std::path::PathBuf::from(self.output_path.trim());
        if path.as_os_str().is_empty() {
            path = std::path::PathBuf::from("render");
        }
        path.set_extension(extension);
        let mut rgb = Vec::with_capacity(image.width * image.height * 3);
        for color in &image.pixels {
            rgb.extend_from_slice(&color.to_rgb8());
        }
        let Some(buffer) = RgbImage::from_raw(image.width as u32, image.height as u32, rgb) else {
            self.status = "Не удалось преобразовать изображение.".to_owned();
            return;
        };
        match buffer.save_with_format(&path, format) {
            Ok(()) => {
                self.status = format!("Сохранено: {}", path.display());
            }
            Err(error) => {
                self.status = format!("Ошибка сохранения: {error}");
            }
        }
    }

    fn draw_controls(&mut self, ui: &mut egui::Ui) -> bool {
        let mut should_render = false;
        ui.heading("Сцена");
        ui.horizontal(|ui| {
            if ui.button("＋ Сфера").clicked() {
                self.objects.push(EditableSphere {
                    center: [(self.objects.len() as f64) * 0.8 - 0.4, 0.0, -1.0],
                    ..EditableSphere::default()
                });
                self.selected = Some(self.objects.len() - 1);
            }
            if ui.button("Удалить").clicked() {
                if let Some(index) = self.selected.filter(|i| *i < self.objects.len()) {
                    self.objects.remove(index);
                    self.selected = if self.objects.is_empty() {
                        None
                    } else {
                        Some(index.min(self.objects.len() - 1))
                    };
                }
            }
        });

        egui::ScrollArea
            ::vertical()
            .max_height(160.0)
            .show(ui, |ui| {
                for (index, sphere) in self.objects.iter().enumerate() {
                    ui.selectable_value(
                        &mut self.selected,
                        Some(index),
                        format!("Сфера {} · r={:.2}", index + 1, sphere.radius)
                    );
                }
            });

        if let Some(index) = self.selected.filter(|i| *i < self.objects.len()) {
            let sphere = &mut self.objects[index];
            ui.separator();
            ui.label(format!("Параметры сферы {}", index + 1));
            for (axis, label) in ["X", "Y", "Z"].iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(*label);
                    ui.add(egui::DragValue::new(&mut sphere.center[axis]).speed(0.05));
                });
            }
            ui.horizontal(|ui| {
                ui.label("Радиус");
                ui.add(
                    egui::DragValue
                        ::new(&mut sphere.radius)
                        .speed(0.02)
                        .range(0.05..=10.0)
                );
            });
            ui.color_edit_button_rgb(&mut sphere.color);
            egui::ComboBox
                ::from_label("Материал")
                .selected_text(sphere.surface.label())
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut sphere.surface, SurfaceKind::Matte, "Matte");
                    ui.selectable_value(&mut sphere.surface, SurfaceKind::Metal, "Metal");
                    ui.selectable_value(&mut sphere.surface, SurfaceKind::Glass, "Glass");
                });
        }

        ui.separator();
        ui.heading("Камера");
        for (axis, label) in ["X", "Y", "Z"].iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("Позиция {label}"));
                ui.add(egui::DragValue::new(&mut self.camera_from[axis]).speed(0.05));
            });
        }
        ui.horizontal(|ui| {
            ui.label("Вертикальный FOV");
            ui.add(
                egui::DragValue
                    ::new(&mut self.vertical_fov)
                    .speed(0.5)
                    .range(5.0..=120.0)
            );
        });

        ui.separator();
        ui.heading("Качество превью");
        ui.horizontal(|ui| {
            ui.label("Ширина");
            ui.add(egui::DragValue::new(&mut self.width).range(64..=1280));
            ui.label("Высота");
            ui.add(egui::DragValue::new(&mut self.height).range(64..=720));
        });
        ui.horizontal(|ui| {
            ui.label("Сэмплы");
            ui.add(egui::DragValue::new(&mut self.samples).range(1..=128));
            ui.label("Глубина");
            ui.add(egui::DragValue::new(&mut self.depth).range(1..=64));
        });
        should_render = ui.button("Рендер превью").clicked();
        should_render
    }
}

impl eframe::App for SceneEditor {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let should_render = {
            let mut render_now = false;
            egui::SidePanel
                ::left("scene_controls")
                .resizable(true)
                .default_width(300.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        render_now = self.draw_controls(ui);
                    });
                });
            render_now
        };
        let mut save_extension = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Просмотр сцены");
            ui.separator();
            if let Some(texture) = &self.preview {
                let available = ui.available_size();
                let original = texture.size_vec2();
                let scale = (available.x / original.x).min(available.y / original.y).min(1.0);
                ui.image((texture.id(), original * scale.max(0.1)));
            } else {
                ui.centered_and_justified(|ui| {
                    ui.label("Настройте сцену слева и запустите рендер превью.");
                });
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Файл (папка запуска)");
                ui.text_edit_singleline(&mut self.output_path);
                if ui.button("Сохранить PNG").clicked() {
                    save_extension = Some("png");
                }
                if ui.button("Сохранить JPEG").clicked() {
                    save_extension = Some("jpg");
                }
            });
            ui.label(&self.status);
        });
        if should_render {
            self.render_preview(ctx);
        }
        if let Some(extension) = save_extension {
            self.save_rendered(extension);
        }
    }
}

pub fn run_editor() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder
            ::default()
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Ray Tracer · Scene Editor",
        options,
        Box::new(|_creation_context| Ok(Box::<SceneEditor>::default()))
    )
}
