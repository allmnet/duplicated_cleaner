use anyhow::Result;
use img_hash::ImageHash;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicUsize, Ordering};
use walkdir::WalkDir;
use rayon::prelude::*;
use image::GenericImageView;

use crate::image_hash;

/// 이미지 파일 정보를 담는 구조체
#[derive(Debug, Clone)]
pub struct ImageInfo {
    pub path: PathBuf,
    pub hash: ImageHash,
    pub file_size: u64,
    pub width: u32,
    pub height: u32,
    pub avg_color_hash: u64, // 빠른 사전 필터링용
}

/// 이미지 그룹 (중복 또는 비슷한 이미지들)
#[derive(Debug, Clone)]
pub struct ImageGroup {
    pub images: Vec<ImageInfo>,
    pub similarity_type: SimilarityType,
}

#[derive(Debug, Clone, PartialEq, Copy)]
pub enum SimilarityType {
    Duplicate,      // 완전히 동일
    VerySimilar,    // 매우 비슷함 (거리 <= 5)
    Similar,        // 비슷함 (거리 <= 10)
    SomewhatSimilar, // 어느정도 비슷함 (거리 <= 15)
}

/// 비교 알고리즘 모드
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ComparisonMode {
    Fast,       // 빠른 모드 (기본 해밍 거리)
    #[default]
    Accurate,   // 정확한 모드 (다중 기준 비교)
    Ai,         // AI 모드 (특징 추출 기반)
}

impl ComparisonMode {
}

/// 폴더에서 이미지 파일을 찾습니다 (진행 상황 업데이트 포함)
pub fn scan_folder(
    folder_path: &Path,
    progress_percentage: Option<Arc<Mutex<f32>>>,
    progress: Option<Arc<Mutex<String>>>,
) -> Result<Vec<PathBuf>> {
    let image_extensions = ["jpg", "jpeg", "png", "gif", "bmp", "webp", "tiff"];
    
    let mut images: Vec<PathBuf> = Vec::new();
    let mut count = 0;
    
    for entry in WalkDir::new(folder_path).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            if let Some(ext) = entry.path().extension().and_then(|ext| ext.to_str()) {
                if image_extensions.contains(&ext.to_lowercase().as_str()) {
                    images.push(entry.path().to_path_buf());
                    count += 1;
                    
                    // 100개마다 진행 상황 업데이트 (0% -> 10%)
                    if count % 100 == 0 {
                        if let Some(ref prog_pct) = progress_percentage {
                            *prog_pct.lock().unwrap() = (count.min(1000) as f32 / 10000.0).min(0.1);
                        }
                        if let Some(ref prog) = progress {
                            *prog.lock().unwrap() = format!("Scanning folder... found {} images", count);
                        }
                    }
                }
            }
        }
    }
    
    Ok(images)
}

/// 빠른 평균 색상 해시 계산 (8x8 그리드의 평균 RGB)
fn calculate_avg_color_hash(img: &image::DynamicImage) -> u64 {
    let resized = img.resize_exact(8, 8, image::imageops::FilterType::Nearest);
    let rgb = resized.to_rgb8();
    let mut hash = 0u64;
    
    for (i, pixel) in rgb.pixels().enumerate() {
        if i >= 21 { break; } // 처음 21개 픽셀만 사용 (64비트에 맞춤)
        let gray = (pixel[0] as u16 + pixel[1] as u16 + pixel[2] as u16) / 3;
        if gray > 128 {
            hash |= 1 << i;
        }
    }
    hash
}

/// 현재 파일명과 진행률을 업데이트하는 콜백과 함께 해시를 계산합니다
/// (병렬 처리로 성능 최적화, AtomicUsize로 스레드 안전성 확보)
pub fn calculate_hashes_with_progress(
    image_paths: Vec<PathBuf>,
    current_file: Arc<Mutex<String>>,
    processed_count: Arc<Mutex<usize>>,
    progress_percentage: Arc<Mutex<f32>>,
    stop_requested: Arc<Mutex<bool>>,
) -> Vec<ImageInfo> {
    let processed = Arc::new(AtomicUsize::new(0));
    let total = image_paths.len();
    
    // 병렬 처리로 이미지 오픈 시간 단축
    let results: Vec<ImageInfo> = image_paths
        .par_iter()
        .filter_map(|path| {
            if *stop_requested.lock().unwrap() {
                return None;
            }

            // 이미지 열기 (해상도와 평균 색상 해시를 위해)
            let img = image::open(path).ok()?;
            let width = img.width();
            let height = img.height();
            let avg_color_hash = calculate_avg_color_hash(&img);
            
            let hash = image_hash::calculate_hash(path).ok()?;
            let file_size = std::fs::metadata(path).ok()?.len();

            // 처리 완료 후 카운트 증가 (원자적 연산)
            let count = processed.fetch_add(1, Ordering::SeqCst) + 1;
            *processed_count.lock().unwrap() = count;
            
            // 진행률: 10% + (현재 진행 / 총 개수) * 30% (10% -> 40%)
            let hash_progress = 0.1 + ((count as f32 / total as f32) * 0.3);
            *progress_percentage.lock().unwrap() = hash_progress;
            
            if let Ok(file_name) = path
                .file_name()
                .ok_or(())
                .map(|n| n.to_string_lossy().to_string())
            {
                *current_file.lock().unwrap() = file_name;
            }

            Some(ImageInfo {
                path: path.clone(),
                hash,
                file_size,
                width,
                height,
                avg_color_hash,
            })
        })
        .collect();

    results
}

/// 두 이미지가 비교할 가치가 있는지 사전 필터링 (최적화 1,2,3)
pub fn should_compare(img1: &ImageInfo, img2: &ImageInfo) -> bool {
    // 1. 파일 크기 기반 필터링 (30% 이상 차이나면 스킵)
    let size_ratio = if img1.file_size > img2.file_size {
        img2.file_size as f64 / img1.file_size as f64
    } else {
        img1.file_size as f64 / img2.file_size as f64
    };
    
    if size_ratio < 0.7 {
        return false;
    }
    
    // 2. 해상도 기반 필터링 (정확히 같거나 리사이즈 관계)
    let resolution_match = 
        (img1.width == img2.width && img1.height == img2.height) ||
        (img1.width * 2 == img2.width && img1.height * 2 == img2.height) ||
        (img2.width * 2 == img1.width && img2.height * 2 == img1.height) ||
        (img1.width / 2 == img2.width && img1.height / 2 == img2.height) ||
        (img2.width / 2 == img1.width && img2.height / 2 == img1.height);
    
    if !resolution_match {
        // 해상도가 다르면 종횡비 체크
        let aspect1 = img1.width as f32 / img1.height as f32;
        let aspect2 = img2.width as f32 / img2.height as f32;
        let aspect_diff = (aspect1 - aspect2).abs();
        
        if aspect_diff > 0.1 {
            return false;
        }
    }
    
    // 3. 빠른 평균 색상 해시로 1차 필터링 (해밍 거리 < 10)
    let hash_diff = (img1.avg_color_hash ^ img2.avg_color_hash).count_ones();
    if hash_diff > 10 {
        return false;
    }
    
    true
}


/// 중복 및 비슷한 이미지를 그룹화합니다 (모드 선택 가능, 진행 상황 업데이트 포함)
pub fn find_similar_groups_with_mode(
    images: Vec<ImageInfo>,
    similarity_threshold: u32,
    mode: ComparisonMode,
    stop_requested: Option<Arc<Mutex<bool>>>,
    progress_percentage: Option<Arc<Mutex<f32>>>,
    progress: Option<Arc<Mutex<String>>>,
    groups_current: Option<Arc<Mutex<Vec<ImageGroup>>>>,
) -> Vec<ImageGroup> {
    let mut groups: Vec<ImageGroup> = Vec::new();
    let mut processed: HashMap<PathBuf, bool> = HashMap::new();
    let total = images.len();
    let mut groups_found_count = 0usize;
    let update_interval = 10usize; // 10개 그룹마다 UI 업데이트
    
    for i in 0..images.len() {
        // 중지 요청 확인
        if let Some(ref stop_flag) = stop_requested {
            if *stop_flag.lock().unwrap() {
                break;
            }
        }
        
        // 진행 상황 업데이트 (10개마다, 40% -> 100%)
        if i % 10 == 0 {
            if let Some(ref prog_pct) = progress_percentage {
                let progress_val = 0.4 + ((i as f32 / total as f32) * 0.6);
                *prog_pct.lock().unwrap() = progress_val;
            }
            if let Some(ref prog) = progress {
                *prog.lock().unwrap() = format!("Finding similar images... {}/{}", i, total);
            }
        }
        
        if processed.contains_key(&images[i].path) {
            continue;
        }
        
        let mut group_images = vec![images[i].clone()];
        let mut min_distance = u32::MAX;
        
        for j in (i + 1)..images.len() {
            if processed.contains_key(&images[j].path) {
                continue;
            }
            
            // 사전 필터링: 비교할 가치가 없으면 스킵
            if !should_compare(&images[i], &images[j]) {
                continue;
            }
            
            let distance = match mode {
                ComparisonMode::Fast => {
                    image_hash::hamming_distance(&images[i].hash, &images[j].hash)
                }
                ComparisonMode::Accurate => {
                    calculate_similarity_score(&images[i].hash, &images[j].hash, &images[i].path, &images[j].path)
                }
                ComparisonMode::Ai => {
                    // AI 모드는 별도로 처리됨 (main.rs에서)
                    // 여기선 정확도 모드로 대체
                    calculate_similarity_score(&images[i].hash, &images[j].hash, &images[i].path, &images[j].path)
                }
            };
            
            if distance <= similarity_threshold {
                group_images.push(images[j].clone());
                processed.insert(images[j].path.clone(), true);
                
                if distance < min_distance {
                    min_distance = distance;
                }
            }
        }
        
        if group_images.len() > 1 {
            // 파일 크기 기준으로 정렬 (큰 파일이 먼저 = 원본 추천)
            group_images.sort_by(|a, b| b.file_size.cmp(&a.file_size));
            
            let similarity_type = if min_distance == 0 {
                SimilarityType::Duplicate
            } else if min_distance <= 5 {
                SimilarityType::VerySimilar
            } else if min_distance <= 10 {
                SimilarityType::Similar
            } else {
                SimilarityType::SomewhatSimilar
            };
            
            let new_group = ImageGroup {
                images: group_images,
                similarity_type,
            };
            
            groups.push(new_group.clone());
            groups_found_count += 1;
            
            // 발견된 그룹을 주기적으로 업데이트 (10개마다)
            if groups_found_count % update_interval == 0 {
                if let Some(ref gc) = groups_current {
                    let mut sorted_groups = groups.clone();
                    sorted_groups.sort_by_key(|g| {
                        match g.similarity_type {
                            SimilarityType::Duplicate => 0,
                            SimilarityType::VerySimilar => 1,
                            SimilarityType::Similar => 2,
                            SimilarityType::SomewhatSimilar => 3,
                        }
                    });
                    *gc.lock().unwrap() = sorted_groups;
                }
            }
        }
        
        processed.insert(images[i].path.clone(), true);
    }
    
    // 그룹을 유사도 거리로 정렬 (더 비슷한 것부터 먼저)
    groups.sort_by_key(|g| {
        match g.similarity_type {
            SimilarityType::Duplicate => 0,
            SimilarityType::VerySimilar => 1,
            SimilarityType::Similar => 2,
            SimilarityType::SomewhatSimilar => 3,
        }
    });
    
    // 최종 결과 업데이트
    if let Some(ref gc) = groups_current {
        *gc.lock().unwrap() = groups.clone();
    }
    
    groups
}

/// 정확한 비교 모드에서 사용: 다중 기준의 유사도 계산
fn calculate_similarity_score(hash1: &ImageHash, hash2: &ImageHash, path1: &PathBuf, path2: &PathBuf) -> u32 {
    // 기본 해밍 거리
    let hamming = image_hash::hamming_distance(hash1, hash2);
    
    // 파일 확장자가 다르면 거리 증가 (다른 포맷일 가능성)
    let ext_penalty = {
        let ext1 = path1.extension().and_then(|e| e.to_str()).unwrap_or("");
        let ext2 = path2.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext1.to_lowercase() != ext2.to_lowercase() && hamming < 3 {
            2 // 패널티 (해시는 비슷하지만 다른 포맷)
        } else {
            0
        }
    };
    
    // 파일 크기 비율 확인
    let size_ratio_penalty = {
        if let (Ok(m1), Ok(m2)) = (std::fs::metadata(path1), std::fs::metadata(path2)) {
            let size1 = m1.len();
            let size2 = m2.len();
            let ratio = if size1 > size2 {
                size2 as f64 / size1 as f64
            } else {
                size1 as f64 / size2 as f64
            };
            
            if ratio < 0.3 && hamming < 5 {
                3 // 크기가 매우 다름
            } else if ratio < 0.5 && hamming < 3 {
                1 // 크기가 다름
            } else {
                0
            }
        } else {
            0
        }
    };
    
    hamming + ext_penalty + size_ratio_penalty
}
