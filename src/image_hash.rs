use anyhow::Result;
use img_hash::{HasherConfig, ImageHash};
use std::path::Path;

/// 이미지의 perceptual hash를 계산합니다
/// (썸네일 리사이즈로 성능 최적화)
pub fn calculate_hash(path: &Path) -> Result<ImageHash> {
    let img = image::open(path)?;
    // 썸네일로 리사이즈 (빠른 해시 계산)
    let thumbnail = img.thumbnail(512, 512);
    let hasher = HasherConfig::new().to_hasher();
    let hash = hasher.hash_image(&thumbnail);
    Ok(hash)
}

/// 두 해시 간의 해밍 거리를 계산합니다 (0-64, 낮을수록 비슷함)
pub fn hamming_distance(hash1: &ImageHash, hash2: &ImageHash) -> u32 {
    hash1.dist(hash2)
}

/// 두 이미지가 동일한지 확인합니다 (해밍 거리 0)
#[allow(dead_code)]
pub fn is_duplicate(hash1: &ImageHash, hash2: &ImageHash) -> bool {
    hamming_distance(hash1, hash2) == 0
}

/// 두 이미지가 비슷한지 확인합니다 (해밍 거리 <= 임계값)
/// 임계값 권장: 5-10 (매우 비슷함), 10-15 (비슷함), 15-20 (어느정도 비슷함)
#[allow(dead_code)]
pub fn is_similar(hash1: &ImageHash, hash2: &ImageHash, threshold: u32) -> bool {
    hamming_distance(hash1, hash2) <= threshold
}
