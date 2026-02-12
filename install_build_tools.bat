@echo off
echo ========================================
echo Visual Studio Build Tools 설치 안내
echo ========================================
echo.
echo 다음 단계를 따라주세요:
echo.
echo 1. 브라우저가 자동으로 열립니다
echo 2. "Build Tools for Visual Studio 2022" 다운로드
echo 3. 설치 프로그램 실행
echo 4. "워크로드" 탭에서 "C++를 사용한 데스크톱 개발" 선택
echo 5. 설치 후 이 터미널을 종료하고 새 터미널을 열어주세요
echo 6. 새 터미널에서: cargo build --release
echo.
echo ========================================
echo.
pause
start https://visualstudio.microsoft.com/ko/visual-cpp-build-tools/
