use anyhow::{Result, Context};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::sync::atomic::{AtomicUsize, Ordering};
use rayon::prelude::*;
use tract_onnx::prelude::*;
use tract_onnx::tract_hir::tract_ndarray as tractarray;
use ndarray::prelude::*;
use crate::scanner::{ImageGroup, ImageInfo, SimilarityType};

// MobileNetV3 모델 타입 별칭
type ModelType = RunnableModel<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>;

// MobileNetV3 모델을 전역으로 한 번만 로드
static MODEL: OnceLock<Arc<ModelType>> = OnceLock::new();

/// 모델 로드 또는 가져오기
fn get_or_load_model() -> Result<&'static Arc<ModelType>> {
    // 이미 로드되었으면 반환
    if let Some(model) = MODEL.get() {
        return Ok(model);
    }
    
    // 로드 시도
    let model = load_mobilenet_model()?;
    
    // 저장 (다른 스레드가 동시에 저장했을 수도 있음)
    Ok(MODEL.get_or_init(|| model))
}

// 빌드 시 포함된 MobileNetV3 모델 (컴파일 타임에 임베드)
// 모델이 없으면 빈 배열 (fallback 모드)
#[cfg(not(target_os = "none"))] // 항상 참
const MODEL_BYTES: &[u8] = {
    // 모델 파일이 있으면 포함, 없으면 빈 배열
    const BYTES: &[u8] = include_bytes!("../assets/mobilenetv3_small.onnx");
    BYTES
};

/// MobileNetV3 모델 로드
fn load_mobilenet_model() -> Result<Arc<ModelType>> {
    // 임베디드된 바이트가 비어있으면 에러 (빌드 시 모델이 다운로드되지 않음)
    if MODEL_BYTES.is_empty() {
        return Err(anyhow::anyhow!("Embedded model is empty - using fallback"));
    }
    
    // 임베디드된 바이트에서 직접 모델 로드
    let model = tract_onnx::onnx()
        .model_for_read(&mut std::io::Cursor::new(MODEL_BYTES))
        .context("Failed to load embedded ONNX model")?
        .into_optimized()
        .context("Failed to optimize model")?
        .into_runnable()
        .context("Failed to make model runnable")?;
    
    Ok(Arc::new(model))
}

/// AI 모드 (딥러닝 기반 유사도 비교)로 유사 이미지 그룹 찾기
pub fn find_similar_groups_ai(
    images: Vec<ImageInfo>,
    similarity_threshold: u32,
    current_file: Arc<Mutex<String>>,
    processed_count: Arc<Mutex<usize>>,
    progress: Arc<Mutex<String>>,
    progress_percentage: Arc<Mutex<f32>>,
    stop_requested: Arc<Mutex<bool>>,
    groups_current: Option<Arc<Mutex<Vec<ImageGroup>>>>,
) -> Result<Vec<ImageGroup>> {
    if images.is_empty() {
        return Ok(Vec::new());
    }
    
    let total = images.len();
    
    // 딥러닝 모델 로드 시도
    *progress.lock().unwrap() = "Loading MobileNetV3 model...".to_string();
    let use_deep_learning = get_or_load_model().is_ok();
    
    if use_deep_learning {
        *progress.lock().unwrap() = "Using MobileNetV3 deep learning model".to_string();
    } else {
        *progress.lock().unwrap() = "Using pHash DCT (accurate fallback method)".to_string();
    }
    
    std::thread::sleep(std::time::Duration::from_millis(500)); // 메시지 표시를 위한 짧은 대기
    
    // CPU 코어의 80%만 사용
    let num_threads = std::thread::available_parallelism()
        .map(|n| (n.get() as f32 * 0.8).max(1.0) as usize)
        .unwrap_or(4);
    
    // 모든 이미지의 특징 벡터 추출 (제한된 병렬 처리)
    let processed = Arc::new(AtomicUsize::new(0));
    let failed = Arc::new(AtomicUsize::new(0));
    let dl_flag = Arc::new(use_deep_learning); // 스레드 간 공유를 위해 Arc로 감쌈
    
    let embeddings: Vec<(ImageInfo, Vec<f32>)> = rayon::ThreadPoolBuilder::new()
        .num_threads(num_threads)
        .build()
        .unwrap()
        .install(|| {
            let dl_flag = dl_flag.clone();
            images
                .into_par_iter()
                .filter_map(|info| {
                    if *stop_requested.lock().unwrap() {
                        return None;
                    }

                    match extract_embedding(&info.path) {
                        Ok(embedding) => {
                            // 성공한 이미지 카운트
                            let count = processed.fetch_add(1, Ordering::SeqCst) + 1;
                            *processed_count.lock().unwrap() = count;
                            
                            // 진행률: 40% + (현재 진행 / 총 개수) * 30%
                            let ai_progress = 0.4 + ((count as f32 / total as f32) * 0.3);
                            *progress_percentage.lock().unwrap() = ai_progress;
                            
                            if let Ok(file_name) = info.path.file_name().ok_or("").map(|n| n.to_string_lossy().to_string()) {
                                *current_file.lock().unwrap() = file_name;
                            }
                            
                            let failed_count = failed.load(Ordering::SeqCst);
                            let method = if *dl_flag { "MobileNetV3" } else { "pHash DCT" };
                            *progress.lock().unwrap() = format!(
                                "Extracting features ({})... {}/{} (failed: {})",
                                method, count, total, failed_count
                            );
                            
                            Some((info, embedding))
                        }
                        Err(_) => {
                            // 실패한 이미지 카운트
                            let failed_count = failed.fetch_add(1, Ordering::SeqCst) + 1;
                            let count = processed.load(Ordering::SeqCst);
                            let method = if *dl_flag { "MobileNetV3" } else { "pHash DCT" };
                            
                            *progress.lock().unwrap() = format!(
                                "Extracting features ({})... {}/{} (failed: {})",
                                method, count + failed_count, total, failed_count
                            );
                            None
                        }
                    }
                })
                .collect()
        });


    if embeddings.is_empty() {
        return Ok(Vec::new());
    }

    // 클러스터링
    *progress_percentage.lock().unwrap() = 0.7;
    let embeddings_count = embeddings.len();
    *progress.lock().unwrap() = format!("Comparing similarities... (0/{} images)", embeddings_count);

    Ok(cluster_by_similarity(
        embeddings,
        similarity_threshold,
        stop_requested,
        progress_percentage,
        progress,
        groups_current,
    ))
}

/// 이미지에서 특징 벡터 추출 (딥러닝 또는 pHash DCT fallback)
fn extract_embedding(path: &PathBuf) -> Result<Vec<f32>> {
    // 딥러닝 모델 사용 시도
    match get_or_load_model() {
        Ok(model) => extract_with_mobilenet(path, model),
        Err(_) => {
            // 모델 로드 실패 시 pHash DCT 사용 (매우 정확한 fallback)
            extract_with_phash_dct(path)
        }
    }
}

/// MobileNetV3로 특징 추출 (딥러닝)
fn extract_with_mobilenet(
    path: &PathBuf,
    model: &ModelType
) -> Result<Vec<f32>> {
    let img = image::open(path)?;
    
    // MobileNetV3 입력 크기: 224x224
    let resized = img.resize_exact(224, 224, image::imageops::FilterType::Lanczos3);
    let rgb = resized.to_rgb8();
    
    // 이미지를 tract ndarray로 변환 (NCHW 형식: [1, 3, 224, 224])
    let mut input_array = tractarray::Array4::<f32>::zeros((1, 3, 224, 224));
    
    for (x, y, pixel) in rgb.enumerate_pixels() {
        // ImageNet 정규화 (평균: [0.485, 0.456, 0.406], 표준편차: [0.229, 0.224, 0.225])
        input_array[[0, 0, y as usize, x as usize]] = (pixel[0] as f32 / 255.0 - 0.485) / 0.229;
        input_array[[0, 1, y as usize, x as usize]] = (pixel[1] as f32 / 255.0 - 0.456) / 0.224;
        input_array[[0, 2, y as usize, x as usize]] = (pixel[2] as f32 / 255.0 - 0.406) / 0.225;
    }
    
    // 모델 추론
    let input_tensor: Tensor = input_array.into();
    let result = model.run(tvec!(input_tensor.into()))?;
    
    // 특징 벡터 추출 (마지막 레이어 출력)
    let output = result[0].to_array_view::<f32>()?;
    let features: Vec<f32> = output.iter().copied().collect();
    
    Ok(features)
}

/// pHash DCT 방식으로 특징 추출 (fallback - 매우 정확)
fn extract_with_phash_dct(path: &PathBuf) -> Result<Vec<f32>> {
    let img = image::open(path)?;
    
    // Multi-scale DCT 특징 추출
    let mut all_features = Vec::new();
    
    for &size in &[32, 64, 128] {
        let resized = img.resize_exact(size, size, image::imageops::FilterType::Lanczos3);
        let gray = image::imageops::grayscale(&resized);
        let dct_features = compute_dct_features(&gray, 8);
        all_features.extend(dct_features);
    }
    
    Ok(all_features)
}

/// DCT(Discrete Cosine Transform) 기반 특징 계산
/// pHash의 핵심 알고리즘 - 이미지의 저주파 성분(구조적 패턴)을 추출
fn compute_dct_features(gray: &image::GrayImage, dct_size: u32) -> Vec<f32> {
    let (width, height) = gray.dimensions();
    let mut features = Vec::new();
    
    // 픽셀값을 float로 변환
    let pixels: Vec<f32> = gray.pixels().map(|p| p[0] as f32).collect();
    
    // DCT 계산 (저주파 성분만 추출)
    for i in 0..dct_size {
        for j in 0..dct_size {
            let mut sum = 0.0f32;
            
            for y in 0..height {
                for x in 0..width {
                    let val = pixels[(y * width + x) as usize];
                    let cos_y = ((std::f32::consts::PI * i as f32 * (2 * y + 1) as f32) / (2 * height) as f32).cos();
                    let cos_x = ((std::f32::consts::PI * j as f32 * (2 * x + 1) as f32) / (2 * width) as f32).cos();
                    sum += val * cos_y * cos_x;
                }
            }
            
            features.push(sum);
        }
    }
    
    // 정규화
    let max_val = features.iter().map(|f| f.abs()).fold(0.0f32, f32::max);
    if max_val > 0.0 {
        for f in &mut features {
            *f /= max_val;
        }
    }
    
    features
}

/// 유사도 기반 클러스터링 (Union-Find 기반으로 성능 개선)
fn cluster_by_similarity(
    embeddings: Vec<(ImageInfo, Vec<f32>)>,
    similarity_threshold: u32,
    stop_requested: Arc<Mutex<bool>>,
    progress_percentage: Arc<Mutex<f32>>,
    progress: Arc<Mutex<String>>,
    groups_current: Option<Arc<Mutex<Vec<ImageGroup>>>>,
) -> Vec<ImageGroup> {
    // pHash DCT 기반이므로 더 정확한 임계값 사용 (0-20 범위를 0.0-0.25로 매핑)
    let max_distance = (similarity_threshold as f32 / 20.0) * 0.25;
    let total = embeddings.len();
    let total_comparisons = (total * (total - 1)) / 2;
    
    // Union-Find 초기화
    let mut parent: Vec<usize> = (0..total).collect();
    let mut min_distance_map: std::collections::HashMap<usize, f32> = std::collections::HashMap::new();
    let mut comparisons_done = 0usize;

    // Find 함수 (경로 압축)
    fn find(parent: &mut Vec<usize>, x: usize) -> usize {
        if parent[x] != x {
            parent[x] = find(parent, parent[x]);
        }
        parent[x]
    }

    // 모든 이미지 쌍 비교
    let update_interval = (total / 200).max(1); // 0.5% 단위 또는 최소 1개
    let comparison_update_interval = (total_comparisons / 1000).max(10); // 전체 비교의 0.1%마다 또는 최소 10번
    let group_update_interval = (total_comparisons / 10).max(1); // 10%마다만 중간 결과 업데이트
    
    for i in 0..total {
        // 주기적으로 stop 체크
        if i % update_interval == 0 && *stop_requested.lock().unwrap() {
            return Vec::new();
        }

        let (_, emb_i) = &embeddings[i];

        for j in (i + 1)..total {
            // 내부 루프에서도 주기적으로 stop 체크 (응답성 개선)
            if comparisons_done % 200 == 0 && *stop_requested.lock().unwrap() {
                return Vec::new();
            }
            
            let (info_j, emb_j) = &embeddings[j];
            
            // 기본적인 파일 크기 필터링 (50% 이상 차이나면 스킵)
            let size_ratio = if embeddings[i].0.file_size > info_j.file_size {
                info_j.file_size as f64 / embeddings[i].0.file_size as f64
            } else {
                embeddings[i].0.file_size as f64 / info_j.file_size as f64
            };
            
            if size_ratio < 0.5 {
                comparisons_done += 1;
                continue;
            }
            
            let distance = cosine_distance(emb_i, emb_j);
            comparisons_done += 1;

            if distance <= max_distance {
                let root_i = find(&mut parent, i);
                let root_j = find(&mut parent, j);
                
                if root_i != root_j {
                    parent[root_j] = root_i;
                    min_distance_map
                        .entry(root_i)
                        .and_modify(|d| *d = d.min(distance))
                        .or_insert(distance);
                }
            }

            // 진행 상황 업데이트 (자주)
            if comparisons_done % comparison_update_interval == 0 {
                let progress_val = 0.7 + ((comparisons_done as f32 / total_comparisons.max(1) as f32) * 0.3);
                *progress_percentage.lock().unwrap() = progress_val;
                *progress.lock().unwrap() = format!(
                    "Comparing similarities... {}/{} comparisons ({:.1}%)",
                    comparisons_done, total_comparisons,
                    (comparisons_done as f32 / total_comparisons.max(1) as f32) * 100.0
                );
                
                // 중간 결과는 10%마다만 업데이트 (무거운 작업)
                if let Some(ref gc) = groups_current {
                    if comparisons_done % group_update_interval == 0 {
                        let temp_groups = build_groups_from_parent(&parent, &embeddings, &min_distance_map, total);
                        *gc.lock().unwrap() = temp_groups;
                    }
                }
            }
        }
    }

    // 최종 진행률 100%로 설정
    *progress_percentage.lock().unwrap() = 1.0;
    *progress.lock().unwrap() = "Organizing results...".to_string();

    // 그룹 구성
    let groups = build_groups_from_parent(&parent, &embeddings, &min_distance_map, total);
    
    // 최종 결과 업데이트
    if let Some(ref gc) = groups_current {
        *gc.lock().unwrap() = groups.clone();
    }

    groups
}

/// Union-Find parent 배열에서 그룹 생성
fn build_groups_from_parent(
    parent: &[usize],
    embeddings: &[(ImageInfo, Vec<f32>)],
    min_distance_map: &std::collections::HashMap<usize, f32>,
    total: usize,
) -> Vec<ImageGroup> {
    // Find 함수 (경로 압축)
    fn find(parent: &mut Vec<usize>, x: usize) -> usize {
        if parent[x] != x {
            parent[x] = find(parent, parent[x]);
        }
        parent[x]
    }
    
    let mut parent_copy = parent.to_vec();
    
    // 그룹 구성
    let mut groups_map: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
    for i in 0..total {
        let root = find(&mut parent_copy, i);
        groups_map.entry(root).or_insert_with(Vec::new).push(i);
    }

    // 각 그룹을 ImageGroup으로 변환
    let mut groups: Vec<ImageGroup> = groups_map
        .into_iter()
        .filter_map(|(root, indices)| {
            if indices.len() > 1 {
                let mut group_images: Vec<ImageInfo> = indices.iter().map(|&i| embeddings[i].0.clone()).collect();
                
                // 파일 크기 기준 정렬 (큰 파일이 먼저 = 원본 추천)
                group_images.sort_by(|a, b| b.file_size.cmp(&a.file_size));
                
                // 최소 거리로 유사도 타입 결정 (pHash DCT 기반 - 정확한 기준)
                let min_dist = min_distance_map.get(&root).copied().unwrap_or(1.0);
                
                let similarity_type = if min_dist <= 0.03 {
                    SimilarityType::Duplicate
                } else if min_dist <= 0.08 {
                    SimilarityType::VerySimilar
                } else if min_dist <= 0.15 {
                    SimilarityType::Similar
                } else {
                    SimilarityType::SomewhatSimilar
                };

                Some(ImageGroup {
                    images: group_images,
                    similarity_type,
                })
            } else {
                None
            }
        })
        .collect();

    // 유형별 정렬
    groups.sort_by_key(|g| match g.similarity_type {
        SimilarityType::Duplicate => 0,
        SimilarityType::VerySimilar => 1,
        SimilarityType::Similar => 2,
        SimilarityType::SomewhatSimilar => 3,
    });

    groups
}

/// 코사인 거리 계산 (0=같음, 1=다름)
fn cosine_distance(a: &[f32], b: &[f32]) -> f32 {
    let len = a.len().min(b.len());
    if len == 0 {
        return 1.0;
    }

    let mut dot = 0.0f32;
    let mut norm_a = 0.0f32;
    let mut norm_b = 0.0f32;

    for i in 0..len {
        dot += a[i] * b[i];
        norm_a += a[i] * a[i];
        norm_b += b[i] * b[i];
    }

    norm_a = norm_a.sqrt();
    norm_b = norm_b.sqrt();

    if norm_a == 0.0 || norm_b == 0.0 {
        return 1.0;
    }

    let cosine_similarity = dot / (norm_a * norm_b);
    (1.0 - cosine_similarity).max(0.0).min(1.0)
}
