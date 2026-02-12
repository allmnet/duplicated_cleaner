# 🖼️ Image Duplicate Cleaner

AI 딥러닝 기반 이미지 중복 및 유사 이미지 검사 도구

[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-blue)](https://www.microsoft.com/windows)

## 📋 소개

**Image Duplicate Cleaner**는 수백, 수천 장의 이미지 중에서 중복되거나 유사한 이미지를 빠르게 찾아내는 데스크톱 애플리케이션입니다. 

Rust로 개발되어 **매우 빠른 성능**을 자랑하며, **MobileNetV3 딥러닝 모델**을 내장하여 의미론적으로 유사한 이미지까지 정확하게 탐지합니다.

### 주요 특징

- 🦀 **Rust** - 메모리 안전성과 C/C++급 성능
- 🤖 **MobileNetV3** - ImageNet 기반 딥러닝 유사도 분석
- ⚡ **초고속** - 멀티스레드 병렬 처리
- 🎯 **정확도 향상** - 히스토그램에서 딥러닝으로 개선

## ✨ 주요 기능

### 🔍 3가지 스캔 모드

| 모드 | 방식 | 용도 | 특징 |
|------|------|------|------|
| **Hash** | SHA-256 해시 비교 | 완전히 동일한 파일 탐지 | 가장 빠름 |
| **pHash** | Perceptual Hash + DCT | 크기/압축이 다른 유사 이미지 | 균형잡힌 성능 |
| **AI** | MobileNetV3 딥러닝 | 의미론적으로 유사한 이미지 | 가장 정확함 |

### 🤖 MobileNetV3 딥러닝

- ImageNet으로 학습된 경량 딥러닝 모델
- 이미지의 내용(강아지, 자동차, 풍경 등)을 이해하여 유사도 판단
- 색상/밝기 변화, 크기/회전/자르기 변형에 강건
- pHash DCT 폴백 지원 (모델 실패 시)

### 📊 4단계 유사도 분류

```
🟢 중복 (Duplicate)       - 거의 동일한 이미지
🔵 매우 유사 (Very Similar) - 아주 비슷한 이미지
🟡 유사 (Similar)         - 유사한 이미지
🟠 약간 유사 (Somewhat)    - 다소 비슷한 이미지
```

### 🎨 기타 기능

- **멀티스레드 병렬 처리** - Rayon을 활용한 고속 스캔
- **직관적인 GUI** - eframe/egui 기반 반응형 인터페이스
- **일괄 삭제** - 그룹별 선택 및 한 번에 삭제
- **실시간 진행률** - 0.1% 단위 업데이트로 UI 응답성 보장

## 🚀 설치 및 실행

### 요구사항

- Windows 10/11 (64-bit)
- 8GB RAM 이상 권장
- Intel i5 이상 또는 동급 CPU

### 빌드 방법

```bash
# 저장소 클론
git clone https://github.com/yourusername/duplicated_cleaner.git
cd duplicated_cleaner

# MobileNetV3 모델 준비 (선택)
# 빌드 시 자동 다운로드되지만, 수동으로 준비하려면:
# model/MobileNet-v3-Small.onnx 경로에 모델 파일 복사

# Release 빌드
cargo build --release

# 실행
cargo run --release
```

### 실행 파일 사용

1. [Releases](https://github.com/yourusername/duplicated_cleaner/releases) 페이지에서 최신 버전 다운로드
2. `image-duplicate-cleaner.exe` 실행
3. 폴더 선택 → 스캔 모드 선택 → 스캔 시작

## 📖 사용법

1. **폴더 선택**: "Select Folder" 버튼으로 스캔할 폴더 지정
2. **모드 선택**: Hash / pHash / AI 중 선택
3. **스캔 시작**: "Start Scan" 버튼 클릭
4. **결과 확인**: 유사도별로 그룹화된 이미지 확인
5. **삭제**: 불필요한 이미지 선택 후 "Delete Selected" 클릭

### AI 모드 사용 팁

- **최초 빌드**: MobileNetV3 모델(5.4MB) 자동 다운로드
- **다운로드 실패 시**: `model/MobileNet-v3-Small.onnx`에 [모델 파일](https://huggingface.co/qualcomm/MobileNet-v3-Small/resolve/main/MobileNet-v3-Small.onnx) 수동 복사
- **폴백 모드**: 모델 로드 실패 시 pHash DCT로 자동 전환

## 🔧 기술 스택

### 핵심 기술

- **언어**: Rust 2021 Edition
- **GUI**: eframe 0.29, egui 0.29
- **딥러닝**: tract-onnx 0.21 (ONNX Runtime)
- **병렬처리**: rayon 1.10
- **이미지처리**: image 0.23, ndarray 0.15

### 알고리즘

- **SHA-256 해싱** - 완전 중복 탐지
- **Perceptual Hash + DCT** - 시각적 유사도
- **MobileNetV3-Small** - 의미론적 특징 추출
- **Cosine Similarity** - 특징 벡터 거리 측정
- **Union-Find** - 효율적인 이미지 클러스터링

## ⚡ 성능

| 모드 | 이미지 수 | 소요 시간 (참고치) |
|------|-----------|-------------------|
| Hash | 10,000장 | 5-10초 |
| pHash | 1,000장 | 30-60초 |
| AI | 100장 | 20-40초 |

*Intel i5 이상, 8GB RAM 환경 기준*

## 💡 사용 사례

- 📸 **여행 사진 정리** - 중복 촬영/비슷한 각도의 사진 정리
- 💾 **디스크 공간 확보** - 백업/다운로드 폴더의 중복 이미지 제거
- 🎨 **디자인 작업** - 유사한 시안/목업 파일 정리
- 🗂️ **아카이브 관리** - 대량 이미지 라이브러리 정리
- 📱 **스마트폰 백업** - 연속 촬영된 유사 사진 찾기

## 🚀 AI 모드의 강력함

기존 히스토그램 기반 방식의 한계를 극복하고 **MobileNetV3 딥러닝 모델**을 도입했습니다.

### 개선 사항

✅ **색상/밝기 변화에 강건** - 같은 장면의 다른 조명  
✅ **크기/회전/자르기 인식** - 변형된 이미지 탐지  
✅ **의미론적 유사도 판단** - 내용 기반 유사도  
✅ **pHash DCT 폴백** - 모델 실패 시 안전장치

### 작동 원리

```
이미지 → 224x224 리사이즈 → ImageNet 정규화 
→ MobileNetV3 추론 → 특징 벡터 추출 
→ 코사인 유사도 계산 → 클러스터링
```

## 🛠️ 개발 히스토리

### 문제 해결 과정

1. **UI 응답 없음** (1시간+ 멈춤)  
   → 0.1% 단위 진행률 업데이트 추가

2. **전혀 다른 이미지 그룹화**  
   → 히스토그램에서 딥러닝으로 완전 재구현

3. **모델 배포 복잡성**  
   → 빌드 시 자동 다운로드 + 컴파일 타임 임베딩

## 📦 빌드 시스템

### build.rs 기능

- MobileNetV3 모델 자동 다운로드 (Hugging Face)
- 로컬 모델 폴백 (`model/MobileNet-v3-Small.onnx`)
- Windows 리소스 컴파일 (아이콘)

### 컴파일 타임 임베딩

```rust
const MODEL_BYTES: &[u8] = include_bytes!("../assets/mobilenetv3_small.onnx");
```

5.4MB 모델이 실행 파일에 포함되어 별도 설치 불필요

## ⚠️ 주의사항

**이미지 삭제는 되돌릴 수 없습니다!**
- 삭제 전 반드시 선택한 이미지 확인
- 중요한 폴더 스캔 시 백업 권장

## 🤝 기여하기

이슈, 버그 리포트, PR 환영합니다!

1. Fork the Project
2. Create your Feature Branch (`git checkout -b feature/AmazingFeature`)
3. Commit your Changes (`git commit -m 'Add some AmazingFeature'`)
4. Push to the Branch (`git push origin feature/AmazingFeature`)
5. Open a Pull Request

## 📄 라이선스

MIT License - 자유롭게 사용, 수정, 배포 가능

## 📧 연락처

프로젝트 링크: [https://github.com/yourusername/duplicated_cleaner](https://github.com/yourusername/duplicated_cleaner)

---

**Image Duplicate Cleaner** - Made with 🦀 Rust

© 2026 · MIT License · Windows 10/11 지원
