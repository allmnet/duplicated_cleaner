# Windows에서 Rust 설치 가이드

## 문제 해결: MSVC 링커 누락

Windows에서 Rust 프로젝트를 빌드하려면 Microsoft Visual C++ 빌드 도구가 필요합니다.

## 해결 방법

### 옵션 1: Visual Studio Build Tools 설치 (권장)

1. [Visual Studio Build Tools](https://visualstudio.microsoft.com/ko/visual-cpp-build-tools/) 다운로드
2. 설치 시 "C++를 사용한 데스크톱 개발" 워크로드를 선택
3. 설치 완료 후 터미널을 재시작

### 옵션 2: Visual Studio Community Edition 설치

1. [Visual Studio Community](https://visualstudio.microsoft.com/ko/vs/community/) 다운로드
2. 설치 시 "C++를 사용한 데스크톱 개발" 워크로드를 선택
3. 설치 완료 후 터미널을 재시작

### 옵션 3: GNU 툴체인 사용 (대안)

Rust를 GNU 툴체인으로 다시 설치:

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup default stable-x86_64-pc-windows-gnu
```

그리고 MinGW 설치:
1. [MSYS2](https://www.msys2.org/) 다운로드 및 설치
2. MSYS2 터미널에서 실행:
   ```bash
   pacman -S mingw-w64-x86_64-gcc
   ```

## 설치 후 확인

터미널에서 다음 명령어로 확인:

```powershell
cargo --version
rustc --version
```

그 다음 프로젝트 빌드:

```powershell
cd c:\Users\Han\duplicated_cleaner
cargo build --release
```

성공하면 실행:

```powershell
cargo run --release
```
