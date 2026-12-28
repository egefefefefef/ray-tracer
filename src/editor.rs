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
    Triangle,
    Vec3,
};
use std::hash::{ Hash, Hasher };
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    texture_path: String,
    texture: Option<Texture>,
}

#[derive(Clone, Debug)]
struct ModelTriangle {
    points: [[f64; 3]; 3],
    uvs: [(f64, f64); 3],
}

#[derive(Clone, Debug)]
struct EditableMesh {
    name: String,
    triangles: Vec<ModelTriangle>,
    position: [f64; 3],
    scale: f64,
    color: [f32; 3],
    surface: SurfaceKind,
    texture_path: String,
    texture: Option<Texture>,
}

impl Default for EditableSphere {
    fn default() -> Self {
        Self {
            center: [0.0, 0.0, -1.0],
            radius: 0.5,
            color: [0.82, 0.24, 0.14],
            surface: SurfaceKind::Matte,
            texture_path: String::new(),
            texture: None,
        }
    }
}

struct SceneEditor {
    objects: Vec<EditableSphere>,
    selected: Option<usize>,
    meshes: Vec<EditableMesh>,
    selected_mesh: Option<usize>,
    model_path: String,
    camera_from: [f64; 3],
    camera_to: [f64; 3],
    last_drag_delta: [f32; 2],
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
            meshes: Vec::new(),
            selected_mesh: None,
            model_path: String::new(),
            camera_from: [3.0, 2.0, 5.0],
            camera_to: [0.0, 0.0, -1.0],
            last_drag_delta: [0.0, 0.0],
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
            let material = make_material(sphere.surface, color, sphere.texture.as_ref());
            world.add(
                Sphere::new(
                    Point::new(sphere.center[0], sphere.center[1], sphere.center[2]),
                    sphere.radius,
                    material
                )
            );
        }
        for mesh in &self.meshes {
            let color = Color::new(
                mesh.color[0] as f64,
                mesh.color[1] as f64,
                mesh.color[2] as f64
            );
            let material = make_material(mesh.surface, color, mesh.texture.as_ref());
            for face in &mesh.triangles {
                let points = face.points.map(|p| {
                    Point::new(
                        p[0] * mesh.scale + mesh.position[0],
                        p[1] * mesh.scale + mesh.position[1],
                        p[2] * mesh.scale + mesh.position[2]
                    )
                });
                world.add(Triangle::new(points, face.uvs, material.clone()));
            }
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

    fn scene_signature(&self) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for value in self.camera_from.iter().chain(self.camera_to.iter()) {
            value.to_bits().hash(&mut hasher);
        }
        self.vertical_fov.to_bits().hash(&mut hasher);
        self.width.hash(&mut hasher);
        self.height.hash(&mut hasher);
        self.samples.hash(&mut hasher);
        self.depth.hash(&mut hasher);
        for sphere in &self.objects {
            for value in sphere.center.iter() {
                value.to_bits().hash(&mut hasher);
            }
            sphere.radius.to_bits().hash(&mut hasher);
            for value in sphere.color {
                value.to_bits().hash(&mut hasher);
            }
            sphere.surface.hash(&mut hasher);
            sphere.texture_path.hash(&mut hasher);
            sphere.texture.is_some().hash(&mut hasher);
        }
        for mesh in &self.meshes {
            mesh.name.hash(&mut hasher);
            mesh.triangles.len().hash(&mut hasher);
            mesh.position.iter().for_each(|v| v.to_bits().hash(&mut hasher));
            mesh.scale.to_bits().hash(&mut hasher);
            mesh.color.iter().for_each(|v| v.to_bits().hash(&mut hasher));
            mesh.surface.hash(&mut hasher);
            mesh.texture_path.hash(&mut hasher);
            mesh.texture.is_some().hash(&mut hasher);
        }
        hasher.finish()
    }

    fn draw_live_view(&mut self, ui: &mut egui::Ui) {
        ui.label("Live 3D view · перетаскивайте мышью, чтобы вращать камеру");
        let available = ui.available_size();
        let viewport_size = egui::vec2(available.x.max(320.0), available.y.clamp(280.0, 560.0));
        let (rect, response) = ui.allocate_exact_size(viewport_size, egui::Sense::drag());
        if response.dragged() {
            let total = response.drag_delta();
            let delta = egui::vec2(
                total.x - self.last_drag_delta[0],
                total.y - self.last_drag_delta[1]
            );
            self.last_drag_delta = [total.x, total.y];
            let target = Vec3::new(self.camera_to[0], self.camera_to[1], self.camera_to[2]);
            let relative =
                Vec3::new(self.camera_from[0], self.camera_from[1], self.camera_from[2]) - target;
            let radius = relative.length().max(0.1);
            let yaw = relative.z.atan2(relative.x) - (delta.x as f64) * 0.008;
            let pitch = (relative.y / radius).clamp(-1.0, 1.0).asin() + (delta.y as f64) * 0.008;
            let pitch = pitch.clamp(-1.45, 1.45);
            self.camera_from = [
                target.x + radius * pitch.cos() * yaw.cos(),
                target.y + radius * pitch.sin(),
                target.z + radius * pitch.cos() * yaw.sin(),
            ];
        } else {
            self.last_drag_delta = [0.0, 0.0];
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(23, 27, 35));
        let origin = Vec3::new(self.camera_from[0], self.camera_from[1], self.camera_from[2]);
        let target = Vec3::new(self.camera_to[0], self.camera_to[1], self.camera_to[2]);
        let forward = (target - origin).unit();
        let right = forward.cross(Vec3::new(0.0, 1.0, 0.0)).unit();
        let up = right.cross(forward).unit();
        let focal = ((rect.height() as f64) * 0.5) / (self.vertical_fov.to_radians() * 0.5).tan();
        let project = |point: Point| -> Option<(egui::Pos2, f64)> {
            let relative = point - origin;
            let depth = relative.dot(forward);
            if depth <= 0.05 {
                return None;
            }
            let x = (rect.center().x as f64) + (relative.dot(right) * focal) / depth;
            let y = (rect.center().y as f64) - (relative.dot(up) * focal) / depth;
            Some((egui::pos2(x as f32, y as f32), depth))
        };

        let grid_color = egui::Color32::from_gray(56);
        for line in -10..=10 {
            let x = line as f64;
            for (a, b) in [
                (Point::new(x, -0.55, -10.0), Point::new(x, -0.55, 10.0)),
                (Point::new(-10.0, -0.55, x), Point::new(10.0, -0.55, x)),
            ] {
                if let (Some((a, _)), Some((b, _))) = (project(a), project(b)) {
                    painter.line_segment([a, b], egui::Stroke::new(1.0, grid_color));
                }
            }
        }

        let mut shapes: Vec<(f64, egui::Shape)> = Vec::new();
        for (index, sphere) in self.objects.iter().enumerate() {
            let center = Point::new(sphere.center[0], sphere.center[1], sphere.center[2]);
            if let Some((screen, depth)) = project(center) {
                let radius = ((sphere.radius * focal) / depth).clamp(
                    2.0,
                    rect.height() as f64
                ) as f32;
                let base = Color::new(
                    sphere.color[0] as f64,
                    sphere.color[1] as f64,
                    sphere.color[2] as f64
                );
                let display_color = sphere.texture
                    .as_ref()
                    .map_or(base, |texture| texture.value(0.5, 0.5, center));
                let [r, g, b] = display_color.to_rgb8();
                shapes.push((
                    depth,
                    egui::Shape::circle_filled(screen, radius, egui::Color32::from_rgb(r, g, b)),
                ));
                if self.selected == Some(index) {
                    shapes.push((
                        depth - 0.001,
                        egui::Shape::circle_stroke(
                            screen,
                            radius,
                            egui::Stroke::new(2.0, egui::Color32::YELLOW)
                        ),
                    ));
                }
            }
        }
        for mesh in &self.meshes {
            let tint = Color::new(mesh.color[0] as f64, mesh.color[1] as f64, mesh.color[2] as f64);
            for face in &mesh.triangles {
                let world_points = face.points.map(|p| {
                    Point::new(
                        p[0] * mesh.scale + mesh.position[0],
                        p[1] * mesh.scale + mesh.position[1],
                        p[2] * mesh.scale + mesh.position[2]
                    )
                });
                let projected: Option<Vec<_>> = world_points
                    .iter()
                    .map(|p| project(*p).map(|v| v.0))
                    .collect();
                if let Some(projected) = projected {
                    let center = (world_points[0] + world_points[1] + world_points[2]) / 3.0;
                    let depth = project(center).map_or(0.0, |v| v.1);
                    let face_color = mesh.texture
                        .as_ref()
                        .map_or(tint, |texture| texture.value(0.5, 0.5, center));
                    let [r, g, b] = face_color.to_rgb8();
                    shapes.push((
                        depth,
                        egui::Shape::convex_polygon(
                            projected,
                            egui::Color32::from_rgb(r, g, b),
                            egui::Stroke::new(0.5, egui::Color32::from_gray(18))
                        ),
                    ));
                }
            }
        }
        shapes.sort_by(|a, b| b.0.total_cmp(&a.0));
        painter.extend(shapes.into_iter().map(|(_, shape)| shape));
        painter.text(
            rect.left_top() + egui::vec2(10.0, 8.0),
            egui::Align2::LEFT_TOP,
            format!("{} сферы · {} OBJ-модели", self.objects.len(), self.meshes.len()),
            egui::FontId::proportional(14.0),
            egui::Color32::WHITE
        );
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
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut sphere.texture_path);
                if ui.button("Загрузить текстуру").clicked() {
                    match read_texture(&sphere.texture_path) {
                        Ok(texture) => {
                            sphere.texture = Some(texture);
                            self.status = "Текстура сферы загружена.".to_owned();
                        }
                        Err(error) => {
                            self.status = error;
                        }
                    }
                }
            });
            if sphere.texture.is_some() && ui.button("Убрать текстуру").clicked() {
                sphere.texture = None;
                sphere.texture_path.clear();
            }
        }

        ui.separator();
        ui.heading("3D модели (Wavefront OBJ)");
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.model_path);
            if ui.button("Импорт OBJ").clicked() {
                match
                    std::fs
                        ::read_to_string(&self.model_path)
                        .map_err(|e| e.to_string())
                        .and_then(|data| parse_obj(&data))
                {
                    Ok(triangles) => {
                        let name = std::path::Path
                            ::new(&self.model_path)
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("model.obj")
                            .to_owned();
                        self.meshes.push(EditableMesh {
                            name,
                            triangles,
                            position: [0.0, 0.0, -1.0],
                            scale: 1.0,
                            color: [0.6, 0.72, 0.9],
                            surface: SurfaceKind::Matte,
                            texture_path: String::new(),
                            texture: None,
                        });
                        self.selected_mesh = Some(self.meshes.len() - 1);
                        self.status = "OBJ-модель добавлена в сцену.".to_owned();
                    }
                    Err(error) => {
                        self.status = format!("Не удалось импортировать OBJ: {error}");
                    }
                }
            }
        });
        for (index, mesh) in self.meshes.iter().enumerate() {
            ui.selectable_value(&mut self.selected_mesh, Some(index), &mesh.name);
        }
        if ui.button("Удалить выбранную модель").clicked() {
            if let Some(index) = self.selected_mesh.filter(|i| *i < self.meshes.len()) {
                self.meshes.remove(index);
                self.selected_mesh = if self.meshes.is_empty() {
                    None
                } else {
                    Some(index.min(self.meshes.len() - 1))
                };
            }
        }
        if let Some(index) = self.selected_mesh.filter(|i| *i < self.meshes.len()) {
            let mesh = &mut self.meshes[index];
            for (axis, label) in ["X", "Y", "Z"].iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("Позиция {label}"));
                    ui.add(egui::DragValue::new(&mut mesh.position[axis]).speed(0.05));
                });
            }
            ui.horizontal(|ui| {
                ui.label("Масштаб");
                ui.add(
                    egui::DragValue
                        ::new(&mut mesh.scale)
                        .speed(0.02)
                        .range(0.01..=100.0)
                );
            });
            ui.color_edit_button_rgb(&mut mesh.color);
            egui::ComboBox
                ::from_label("Материал модели")
                .selected_text(mesh.surface.label())
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut mesh.surface, SurfaceKind::Matte, "Matte");
                    ui.selectable_value(&mut mesh.surface, SurfaceKind::Metal, "Metal");
                    ui.selectable_value(&mut mesh.surface, SurfaceKind::Glass, "Glass");
                });
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut mesh.texture_path);
                if ui.button("Текстура модели").clicked() {
                    match read_texture(&mesh.texture_path) {
                        Ok(texture) => {
                            mesh.texture = Some(texture);
                            self.status = "Текстура модели загружена.".to_owned();
                        }
                        Err(error) => {
                            self.status = error;
                        }
                    }
                }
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
        let old_signature = self.scene_signature();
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
            ui.heading("Интерактивный просмотр сцены");
            self.draw_live_view(ui);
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
                if ui.button("Финальный path-trace рендер").clicked() {
                    save_extension = Some("render");
                }
            });
            ui.label(&self.status);
            if let Some(texture) = &self.preview {
                ui.collapsing("Последний финальный рендер", |ui| {
                    let original = texture.size_vec2();
                    let available = ui.available_size();
                    let scale = (available.x / original.x).min(available.y / original.y).min(1.0);
                    ui.image((texture.id(), original * scale.max(0.1)));
                });
            }
        });
        if old_signature != self.scene_signature() {
            self.preview = None;
            self.rendered_image = None;
            self.status =
                "Сцена изменена: realtime view обновляется сразу. Нажмите финальный рендер для сохранения результата.".to_owned();
        }
        if should_render || save_extension == Some("render") {
            self.render_preview(ctx);
        }
        if let Some(extension) = save_extension.filter(|ext| *ext != "render") {
            self.save_rendered(extension);
        }
    }
}

fn make_material(surface: SurfaceKind, color: Color, texture: Option<&Texture>) -> Material {
    match surface {
        SurfaceKind::Matte =>
            Material::Lambertian(texture.cloned().unwrap_or(Texture::Solid(color))),
        SurfaceKind::Metal =>
            Material::Metal(texture.cloned().unwrap_or(Texture::Solid(color)), 0.08),
        SurfaceKind::Glass => Material::Dielectric(1.5, Color::ONE),
    }
}

fn read_texture(path: &str) -> Result<Texture, String> {
    if path.trim().is_empty() {
        return Err("Укажите путь к файлу текстуры.".to_owned());
    }
    if
        std::path::Path
            ::new(path)
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case("ppm"))
    {
        return Texture::load_ppm(path);
    }
    let decoded = image
        ::open(path)
        .map_err(|error| format!("Не удалось открыть текстуру: {error}"))?;
    let width = decoded.width();
    let height = decoded.height();
    let pixels = decoded
        .to_rgb8()
        .pixels()
        .map(|p| Color::new((p[0] as f64) / 255.0, (p[1] as f64) / 255.0, (p[2] as f64) / 255.0))
        .collect::<Vec<_>>();
    Ok(Texture::Image { width: width as usize, height: height as usize, pixels: Arc::new(pixels) })
}

fn resolve_obj_index(raw: &str, count: usize, line: usize) -> Result<usize, String> {
    let index = raw
        .parse::<isize>()
        .map_err(|_| format!("OBJ line {line}: invalid index '{raw}'"))?;
    if index == 0 {
        return Err(format!("OBJ line {line}: indices are 1-based"));
    }
    let resolved = if index > 0 { index - 1 } else { (count as isize) + index };
    if resolved < 0 || (resolved as usize) >= count {
        return Err(format!("OBJ line {line}: index is out of range"));
    }
    Ok(resolved as usize)
}

fn parse_obj(source: &str) -> Result<Vec<ModelTriangle>, String> {
    let mut vertices: Vec<[f64; 3]> = Vec::new();
    let mut texcoords: Vec<(f64, f64)> = Vec::new();
    let mut triangles = Vec::new();
    for (line_index, source_line) in source.lines().enumerate() {
        let line_number = line_index + 1;
        let line = source_line.split('#').next().unwrap_or("");
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("v") => {
                let coords = parts
                    .take(3)
                    .map(str::parse::<f64>)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| format!("OBJ line {line_number}: invalid vertex"))?;
                if coords.len() != 3 {
                    return Err(format!("OBJ line {line_number}: vertex needs x y z"));
                }
                vertices.push([coords[0], coords[1], coords[2]]);
            }
            Some("vt") => {
                let uv = parts
                    .take(2)
                    .map(str::parse::<f64>)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| format!("OBJ line {line_number}: invalid texture coordinate"))?;
                if uv.len() < 2 {
                    return Err(format!("OBJ line {line_number}: texture coordinate needs u v"));
                }
                texcoords.push((uv[0], uv[1]));
            }
            Some("f") => {
                let mut face = Vec::new();
                for part in parts {
                    let mut fields = part.split('/');
                    let vertex = resolve_obj_index(
                        fields.next().unwrap_or(""),
                        vertices.len(),
                        line_number
                    )?;
                    let uv = fields
                        .next()
                        .filter(|x| !x.is_empty())
                        .map(|x| resolve_obj_index(x, texcoords.len(), line_number))
                        .transpose()?
                        .map(|i| texcoords[i])
                        .unwrap_or((0.0, 0.0));
                    face.push((vertices[vertex], uv));
                }
                if face.len() < 3 {
                    return Err(format!("OBJ line {line_number}: face needs at least 3 vertices"));
                }
                for i in 1..face.len() - 1 {
                    triangles.push(ModelTriangle {
                        points: [face[0].0, face[i].0, face[i + 1].0],
                        uvs: [face[0].1, face[i].1, face[i + 1].1],
                    });
                }
            }
            _ => {}
        }
    }
    if triangles.is_empty() {
        return Err("OBJ contains no faces".to_owned());
    }
    Ok(triangles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obj_import_triangulates_faces_and_keeps_uvs() {
        let data =
            "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nf 1/1 2/2 3/3 4/4\n";
        let triangles = parse_obj(data).unwrap();
        assert_eq!(triangles.len(), 2);
        assert_eq!(triangles[0].uvs, [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)]);
        assert_eq!(triangles[1].points[2], [0.0, 1.0, 0.0]);
    }

    #[test]
    fn obj_import_supports_negative_vertex_indices() {
        let data = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf -3 -2 -1\n";
        assert_eq!(parse_obj(data).unwrap().len(), 1);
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
