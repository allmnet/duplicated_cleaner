use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;
use std::collections::HashMap;

mod image_hash;
mod scanner;
mod ai_similarity;

use scanner::{ImageGroup, SimilarityType, ComparisonMode};

struct AppStrings {
}

impl AppStrings {
    fn new() -> Self {
        Self {}
    }
    
    fn select_folder(&self) -> &str {
        "📁 Select Folder"
    }
    
    fn selected_folder(&self) -> &str {
        "Selected folder: "
    }
    
    fn similarity_threshold(&self) -> &str {
        "Similarity Threshold:"
    }
    
    fn distance(&self) -> &str {
        "Distance"
    }
    
    fn threshold_info(&self) -> &str {
        "(0: Identical, 5: Very similar, 10: Similar, 15: Somewhat similar)"
    }
    
    fn start_scan(&self) -> &str {
        "🔍 Start Scan"
    }
    
    fn found_groups(&self) -> &str {
        "Groups found: "
    }
    
    fn selected_images(&self) -> &str {
        "Selected images: "
    }
    
    fn deleted_images(&self) -> &str {
        "Deleted images: "
    }
    
    fn delete_selected(&self) -> &str {
        "🗑️ Delete Selected Images"
    }
    
    fn select_all_except_first(&self) -> &str {
        "✅ Keep Only First Image in All Groups"
    }
    
    fn deselect_all(&self) -> &str {
        "❌ Deselect All"
    }
    
    fn duplicate(&self) -> &str {
        "🟥 Duplicate"
    }
    
    fn very_similar(&self) -> &str {
        "🟧 Very Similar"
    }
    
    fn similar(&self) -> &str {
        "🟨 Similar"
    }
    
    fn somewhat_similar(&self) -> &str {
        "🟦 Somewhat Similar"
    }
    
    fn group_select_button(&self) -> &str {
        "Select All Except First in This Group"
    }
    
    fn original_recommended(&self) -> &str {
        "⭐ [Original Recommended]"
    }
    
    fn copy(&self) -> &str {
        "   Copy"
    }
    
    fn size(&self) -> &str {
        "Size: "
    }
    
    fn mb(&self) -> &str {
        "MB"
    }
    
    fn no_folder_selected(&self) -> &str {
        "Select a folder and click Start Scan"
    }
    
    fn title(&self) -> &str {
        "Image Duplicate Cleaner"
    }
    
    fn group(&self) -> &str {
        "Group"
    }
    
    fn images_count(&self) -> &str {
        "images"
    }
    
    fn comparison_mode_label(&self) -> &str {
        "Comparison Algorithm:"
    }
    
    fn mode_fast(&self) -> &str {
        "Fast (Basic)"
    }
    
    fn mode_accurate(&self) -> &str {
        "Accurate (Advanced)"
    }
    
    fn mode_ai(&self) -> &str {
        "AI (Similarity, Slow)"
    }
    
    fn mode_accurate_description(&self) -> &str {
        "Accurate mode: Considers file size and extensions for more accurate comparison"
    }
    
    fn mode_ai_description(&self) -> &str {
        "AI mode: Visual similarity using color/edge features (offline)"
    }
}


fn main() -> Result<(), eframe::Error> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1000.0, 700.0])
        .with_title("Image Duplicate Cleaner");

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Image Duplicate Cleaner",
        options,
        Box::new(|cc| {
            setup_korean_font(&cc.egui_ctx);
            Ok(Box::new(DuplicateCleanerApp::new()))
        }),
    )
}

fn setup_korean_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    
    // fonts/NotoSansKR-Regular.ttf 파일이 있으면 사용
    if let Ok(font_data) = std::fs::read("fonts/NotoSansKR-Regular.ttf") {
        fonts.font_data.insert(
            "noto_sans_kr".to_owned(),
            egui::FontData::from_owned(font_data),
        );
        
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_insert_with(Vec::new)
            .insert(0, "noto_sans_kr".to_owned());
    }
    
    ctx.set_fonts(fonts);
}

fn load_app_icon() -> Option<Arc<egui::IconData>> {
    let png_bytes = include_bytes!("../assets/icon.png");
    let image = image::load_from_memory(png_bytes).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    let rgba = image.into_raw();

    Some(Arc::new(egui::IconData { rgba, width, height }))
}

/// 이미지 파일로부터 썸네일을 생성합니다 (120x120 픽셀)
fn load_thumbnail(path: &PathBuf) -> Option<egui::ColorImage> {
    use image::GenericImageView;
    
    match image::open(path) {
        Ok(img) => {
            // 120x120 크기로 축소
            let thumbnail = img.thumbnail(120, 120);
            let rgba = thumbnail.to_rgba8();
            
            Some(egui::ColorImage::from_rgba_unmultiplied(
                [thumbnail.width() as usize, thumbnail.height() as usize],
                &rgba,
            ))
        }
        Err(_) => None, // 이미지 로드 실패시 None 반환
    }
}

#[derive(Default)]
struct DuplicateCleanerApp {
    selected_folder: Option<PathBuf>,
    scanning: bool,
    stop_requested: Arc<Mutex<bool>>,
    scan_progress: Arc<Mutex<String>>,
    scan_progress_percentage: Arc<Mutex<f32>>,
    image_groups: Vec<ImageGroup>,
    image_groups_current: Arc<Mutex<Vec<ImageGroup>>>,
    selected_images: Vec<PathBuf>,
    similarity_threshold: u32,
    deleted_count: usize,
    thumbnail_cache: HashMap<PathBuf, egui::ColorImage>,
    comparison_mode: ComparisonMode,
    current_file: Arc<Mutex<String>>,
    processed_count: Arc<Mutex<usize>>,
    total_count: Arc<Mutex<usize>>,
    start_time: Arc<Mutex<Option<Instant>>>,
    collapsed_groups: std::collections::HashSet<usize>, // 접힌 그룹 ID
}

impl DuplicateCleanerApp {
    fn new() -> Self {
        Self {
            selected_folder: None,
            scanning: false,
            stop_requested: Arc::new(Mutex::new(false)),
            scan_progress: Arc::new(Mutex::new(String::new())),
            scan_progress_percentage: Arc::new(Mutex::new(0.0)),
            image_groups: Vec::new(),
            image_groups_current: Arc::new(Mutex::new(Vec::new())),
            selected_images: Vec::new(),
            similarity_threshold: 5,
            deleted_count: 0,
            thumbnail_cache: HashMap::new(),
            comparison_mode: ComparisonMode::Accurate,
            current_file: Arc::new(Mutex::new(String::new())),
            processed_count: Arc::new(Mutex::new(0)),
            total_count: Arc::new(Mutex::new(0)),
            start_time: Arc::new(Mutex::new(None)),
            collapsed_groups: std::collections::HashSet::new(),
        }
    }

    fn get_thumbnail(&mut self, path: &PathBuf) -> Option<egui::ColorImage> {
        if let Some(image) = self.thumbnail_cache.get(path) {
            return Some(image.clone());
        }

        let thumbnail = load_thumbnail(path);
        if let Some(image) = &thumbnail {
            self.thumbnail_cache.insert(path.clone(), image.clone());
        }

        thumbnail
    }

    fn select_folder(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_folder() {
            self.selected_folder = Some(path);
            self.image_groups.clear();
            self.selected_images.clear();
            self.deleted_count = 0;
        }
    }

    fn start_scan(&mut self) {
        if let Some(folder) = &self.selected_folder {
            self.scanning = true;
            self.image_groups.clear();
            self.image_groups_current.lock().unwrap().clear();
            self.selected_images.clear();
            self.collapsed_groups.clear();
            *self.stop_requested.lock().unwrap() = false;
            *self.processed_count.lock().unwrap() = 0;
            *self.total_count.lock().unwrap() = 0;
            *self.current_file.lock().unwrap() = String::new();
            *self.start_time.lock().unwrap() = Some(Instant::now());
            
            let folder_clone = folder.clone();
            let progress = self.scan_progress.clone();
            let progress_percentage = self.scan_progress_percentage.clone();
            let stop_requested = self.stop_requested.clone();
            let threshold = self.similarity_threshold;
            let groups_current = self.image_groups_current.clone();
            let comparison_mode = self.comparison_mode;
            let current_file = self.current_file.clone();
            let processed_count = self.processed_count.clone();
            let total_count = self.total_count.clone();
            
            thread::spawn(move || {
                // 진행률 초기화
                *progress_percentage.lock().unwrap() = 0.0;
                
                // 폴더 스캔
                *progress.lock().unwrap() = "Searching for image files...".to_string();
                
                if let Ok(image_paths) = scanner::scan_folder(
                    &folder_clone,
                    Some(progress_percentage.clone()),
                    Some(progress.clone()),
                ) {
                    let count = image_paths.len();
                    *total_count.lock().unwrap() = count;
                    *progress_percentage.lock().unwrap() = 0.1; // 10% 完了
                    *progress.lock().unwrap() = format!("Found {} images. Calculating hash...", count);
                    
                    if count == 0 {
                        *progress.lock().unwrap() = "No image files found.".to_string();
                        *groups_current.lock().unwrap() = Vec::new();
                        return;
                    }
                    
                    // 해시 계산
                    let images = scanner::calculate_hashes_with_progress(
                        image_paths,
                        current_file.clone(),
                        processed_count.clone(),
                        progress_percentage.clone(),
                        stop_requested.clone(),
                    );
                    *progress_percentage.lock().unwrap() = 0.4; // 40% 완료
                    
                    *progress.lock().unwrap() = format!("{} images analyzed. Searching for similar images...", images.len());
                    
                    // 유사 그룹 찾기 (선택된 모드 사용)
                    let groups = match comparison_mode {
                        ComparisonMode::Ai => {
                            *progress_percentage.lock().unwrap() = 0.4;
                            *progress.lock().unwrap() = "Extracting features with AI...".to_string();

                            match ai_similarity::find_similar_groups_ai(
                                images, 
                                threshold,
                                current_file.clone(),
                                processed_count.clone(),
                                progress.clone(),
                                progress_percentage.clone(),
                                stop_requested.clone(),
                                Some(groups_current.clone()),
                            ) {
                                Ok(groups) => groups,
                                Err(err) => {
                                    *progress.lock().unwrap() = format!("AI mode error: {}", err);
                                    Vec::new()
                                }
                            }
                        }
                        _ => {
                            *progress_percentage.lock().unwrap() = 0.4;
                            let groups = scanner::find_similar_groups_with_mode(
                                images,
                                threshold,
                                comparison_mode,
                                Some(stop_requested.clone()),
                                Some(progress_percentage.clone()),
                                Some(progress.clone()),
                                Some(groups_current.clone()),
                            );
                            *progress_percentage.lock().unwrap() = 1.0;
                            groups
                        }
                    };
                    
                    // 중지 요청 확인
                    if *stop_requested.lock().unwrap() {
                        *progress.lock().unwrap() = "Scan stopped (showing partial results)".to_string();
                        *groups_current.lock().unwrap() = groups;
                        return;
                    }
                    
                    *progress_percentage.lock().unwrap() = 1.0; // 100% 완료
                    *progress.lock().unwrap() = format!("Done! Found {} groups", groups.len());
                    
                    *groups_current.lock().unwrap() = groups;
                } else {
                    *progress.lock().unwrap() = "Error occurred while scanning folder".to_string();
                    *groups_current.lock().unwrap() = Vec::new();
                }
            });
        }
    }

    fn toggle_image_selection(&mut self, path: &PathBuf) {
        if let Some(pos) = self.selected_images.iter().position(|p| p == path) {
            self.selected_images.remove(pos);
        } else {
            self.selected_images.push(path.clone());
        }
    }

    fn select_all_in_group_except_first(&mut self, group: &ImageGroup) {
        for (idx, img) in group.images.iter().enumerate() {
            if idx > 0 && !self.selected_images.contains(&img.path) {
                self.selected_images.push(img.path.clone());
            }
        }
    }

    fn delete_selected_images(&mut self) {
        let mut deleted = 0;
        for path in &self.selected_images {
            if std::fs::remove_file(path).is_ok() {
                deleted += 1;
            }
        }
        
        self.deleted_count += deleted;
        
        // 삭제된 이미지를 그룹에서 제거
        for group in &mut self.image_groups {
            group.images.retain(|img| !self.selected_images.contains(&img.path));
        }
        
        // 빈 그룹 제거
        self.image_groups.retain(|group| group.images.len() > 1);
        
        // image_groups_current도 함께 업데이트 (UI 새로고침용)
        *self.image_groups_current.lock().unwrap() = self.image_groups.clone();
        
        self.selected_images.clear();
    }
}

impl eframe::App for DuplicateCleanerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let strings = AppStrings::new();
        
        // 스캔 중일 때만 실시간 업데이트 (삭제 후 덮어쓰기 방지)
        if self.scanning {
            self.image_groups = self.image_groups_current.lock().unwrap().clone();
        }
        
        // 스캔 완료 또는 중지 확인
        let progress = self.scan_progress.lock().unwrap().clone();
        if self.scanning && (progress.contains("Done") || progress.contains("stopped")) {
            self.scanning = false;
            // 스캔 완료 시 최종 결과 복사
            self.image_groups = self.image_groups_current.lock().unwrap().clone();
        }
        
        egui::CentralPanel::default()
            .frame(egui::Frame::default().inner_margin(egui::Margin::same(8.0)))
            .show(ctx, |ui| {
            ui.add_space(5.0);

            ui.heading(strings.title());

            // 비교 알고리즘 모드 선택
            ui.horizontal(|ui| {
                ui.label(strings.comparison_mode_label());
                let mut selected_mode = self.comparison_mode;
                ui.radio_value(&mut selected_mode, ComparisonMode::Fast, strings.mode_fast());
                ui.radio_value(&mut selected_mode, ComparisonMode::Accurate, strings.mode_accurate());
                ui.radio_value(&mut selected_mode, ComparisonMode::Ai, strings.mode_ai());
                self.comparison_mode = selected_mode;
            });

            let mode_desc = match self.comparison_mode {
                ComparisonMode::Fast => "",
                ComparisonMode::Accurate => strings.mode_accurate_description(),
                ComparisonMode::Ai => strings.mode_ai_description(),
            };

            if !mode_desc.is_empty() {
                ui.label(egui::RichText::new(mode_desc).size(10.0).color(egui::Color32::GRAY));
            }

            ui.add_space(10.0);

            // 폴더 선택
            ui.horizontal(|ui| {
                if ui.button(strings.select_folder()).clicked() {
                    self.select_folder();
                }
                
                if let Some(folder) = &self.selected_folder {
                    ui.label(format!("{}{}", strings.selected_folder(), folder.display()));
                }
            });

            ui.add_space(10.0);

            // 설정
            ui.horizontal(|ui| {
                ui.label(strings.similarity_threshold());
                ui.add(egui::Slider::new(&mut self.similarity_threshold, 0..=20)
                    .text(strings.distance()));
                ui.label(strings.threshold_info());
            });

            ui.add_space(5.0);

            // 스캔 버튼
            ui.horizontal(|ui| {
                let button_label = if self.scanning {
                    "⏹ Stop"
                } else {
                    strings.start_scan()
                };
                
                if ui.button(button_label).clicked() {
                    if self.scanning {
                        *self.stop_requested.lock().unwrap() = true;
                    } else if self.selected_folder.is_some() {
                        self.start_scan();
                    }
                }

                if self.scanning {
                    ui.spinner();
                }
            });

            // 진행 상황 표시
            if self.scanning {
                ui.add_space(5.0);
                let percentage = *self.scan_progress_percentage.lock().unwrap();
                ui.add(
                    egui::ProgressBar::new(percentage)
                        .show_percentage()
                        .text(format!("{}%", (percentage * 100.0).round() as i32))
                );
                ui.label(self.scan_progress.lock().unwrap().clone());
                
                // 처리 상황 표시
                let current_file = self.current_file.lock().unwrap().clone();
                let processed = *self.processed_count.lock().unwrap();
                let total = *self.total_count.lock().unwrap();
                let start_time = *self.start_time.lock().unwrap();
                
                if !current_file.is_empty() && total > 0 {
                    ui.label(format!("Current file: {}", current_file));
                    ui.label(format!("Processed: {}/{}", processed, total));
                    
                    if let Some(start) = start_time {
                        let elapsed = start.elapsed();
                        let elapsed_secs = elapsed.as_secs();
                        let minutes = elapsed_secs / 60;
                        let seconds = elapsed_secs % 60;
                        ui.label(format!("Elapsed time: {:02}:{:02}", minutes, seconds));
                        
                        if processed > 0 && elapsed_secs > 0 {
                            let speed = processed as f64 / elapsed_secs as f64;
                            ui.label(format!("Processing speed: {:.1} items/sec", speed));
                        }
                    }
                }
            }

            ui.add_space(10.0);

            // 통계
            if !self.image_groups.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(format!("{}{}", strings.found_groups(), self.image_groups.len()));
                    ui.separator();
                    ui.label(format!("{}{}", strings.selected_images(), self.selected_images.len()));
                    ui.separator();
                    ui.label(format!("{}{}", strings.deleted_images(), self.deleted_count));
                });

                ui.add_space(5.0);

                // 액션 버튼
                ui.horizontal(|ui| {
                    if ui.button(strings.delete_selected()).clicked() 
                        && !self.selected_images.is_empty() {
                        self.delete_selected_images();
                    }

                    if ui.button(strings.select_all_except_first()).clicked() {
                        let groups_to_select: Vec<_> = self.image_groups.clone();
                        for group in groups_to_select {
                            self.select_all_in_group_except_first(&group);
                        }
                    }

                    if ui.button(strings.deselect_all()).clicked() {
                        self.selected_images.clear();
                    }
                });
            }

            ui.add_space(5.0);
            ui.separator();
            ui.add_space(5.0);

            // 이미지 그룹 표시 - 나머지 공간 전체를 차지하도록 설정
            let groups_for_display = self.image_groups.clone();
            let available_height = ui.available_height();
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(available_height)
                .show(ui, |ui| {
                for (group_idx, group) in groups_for_display.iter().enumerate() {
                    let similarity_label = match group.similarity_type {
                        SimilarityType::Duplicate => strings.duplicate(),
                        SimilarityType::VerySimilar => strings.very_similar(),
                        SimilarityType::Similar => strings.similar(),
                        SimilarityType::SomewhatSimilar => strings.somewhat_similar(),
                    };

                    let available_width = ui.available_width();
                    ui.group(|ui| {
                        ui.set_width(available_width);
                        ui.horizontal(|ui| {
                            // 접기/펼치기 버튼
                            let is_collapsed = self.collapsed_groups.contains(&group_idx);
                            let collapse_icon = if is_collapsed { "▶" } else { "▼" };
                            if ui.button(collapse_icon).clicked() {
                                if is_collapsed {
                                    self.collapsed_groups.remove(&group_idx);
                                } else {
                                    self.collapsed_groups.insert(group_idx);
                                }
                            }
                            
                            ui.heading(format!("{} {} - {}", strings.group(), group_idx + 1, similarity_label));
                            ui.label(format!("({} {})", group.images.len(), strings.images_count()));
                            
                            if ui.button(strings.group_select_button()).clicked() {
                                self.select_all_in_group_except_first(group);
                            }
                        });

                        // 펼쳐져 있을 때만 이미지 목록 표시
                        if !self.collapsed_groups.contains(&group_idx) {
                            ui.add_space(5.0);

                        for (idx, img) in group.images.iter().enumerate() {
                            let is_selected = self.selected_images.contains(&img.path);
                            
                            let img_available_width = ui.available_width();
                            ui.group(|ui| {
                                ui.set_width(img_available_width);
                                // 썸네일과 정보를 horizontal하게 배치
                                ui.horizontal(|ui| {
                                    // 썸네일 표시 (120x120)
                                    let thumbnail_size = 120.0;
                                    if let Some(color_image) = self.get_thumbnail(&img.path) {
                                        let texture = ui.ctx().load_texture(
                                            img.path.to_string_lossy().to_string(),
                                            color_image,
                                            Default::default(),
                                        );
                                        ui.image(&texture);
                                    } else {
                                        // 이미지 로드 실패시 회색 박스 표시
                                        let painter = ui.painter();
                                        let rect = ui.available_rect_before_wrap();
                                        let rect = egui::Rect::from_min_size(rect.min, egui::Vec2::splat(thumbnail_size));
                                        painter.rect_filled(rect, 0.0, egui::Color32::DARK_GRAY);
                                        ui.allocate_space(egui::Vec2::splat(thumbnail_size));
                                    }
                                    
                                    // 이미지 정보 (체크박스, 경로, 크기)
                                    ui.vertical(|ui| {
                                        let checkbox_label = if idx == 0 {
                                            strings.original_recommended().to_string()
                                        } else {
                                            strings.copy().to_string()
                                        };

                                        let mut selected = is_selected;
                                        if ui.checkbox(&mut selected, &checkbox_label).clicked() {
                                            self.toggle_image_selection(&img.path);
                                        }

                                        // 파일 경로 (여러 줄 가능)
                                        ui.label(egui::RichText::new(img.path.display().to_string())
                                            .size(10.0)
                                            .color(egui::Color32::LIGHT_GRAY));
                                        
                                        ui.label(format!("{}{:.2} {}", strings.size(), img.file_size as f64 / 1_048_576.0, strings.mb()));
                                    });
                                });
                            });
                        }
                        } // 펼쳐진 그룹 끄
                    });

                    ui.add_space(5.0);
                }

                if self.image_groups.is_empty() && !self.scanning {
                    ui.centered_and_justified(|ui| {
                        ui.heading(strings.no_folder_selected());
                    });
                }
            });
        });

        // UI 자동 갱신 (스캔 중일 때만, 100ms 간격으로 제한)
        if self.scanning {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}
