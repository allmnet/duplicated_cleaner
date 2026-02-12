fn main() {
    // MobileNetV3 모델 다운로드 (빌드 시 한 번만)
    download_mobilenet_model();
    
    #[cfg(windows)]
    {
        // 현재 매니페스트 디렉토리를 기준으로 경로 설정
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let icon_path = format!("{}\\assets\\icon.ico", manifest_dir);
        
        if std::path::Path::new(&icon_path).exists() {
            let mut res = winres::WindowsResource::new();
            res.set_icon(&icon_path);
            if let Err(e) = res.compile() {
                eprintln!("Failed to compile resources: {}", e);
            }
        } else {
            eprintln!("Icon file not found at: {}", icon_path);
        }
    }
}

fn download_mobilenet_model() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let model_dir = format!("{}/assets", manifest_dir);
    let model_path = format!("{}/mobilenetv3_small.onnx", model_dir);
    
    // 모델이 이미 있으면 스킵
    if std::path::Path::new(&model_path).exists() {
        println!("cargo:warning=MobileNetV3 model already exists");
        return;
    }
    
    // assets 폴더 생성
    std::fs::create_dir_all(&model_dir).ok();
    
    println!("cargo:warning=Downloading MobileNetV3 model (~5.4MB)...");
    
    let url = "https://huggingface.co/qualcomm/MobileNet-v3-Small/resolve/34576ece80d8d2e79dd1f5b8962c425f083e5787/MobileNet-v3-Small.onnx?download=true";
    
    // reqwest 사용하여 다운로드
    match download_file(url, &model_path) {
        Ok(_) => {
            println!("cargo:warning=MobileNetV3 model downloaded successfully!");
        }
        Err(e) => {
            println!("cargo:warning=Failed to download model: {}. Checking local model...", e);
            
            // 다운로드 실패 시 model/MobileNet-v3-Small.onnx 확인
            let local_model = format!("{}/model/MobileNet-v3-Small.onnx", manifest_dir);
            if std::path::Path::new(&local_model).exists() {
                println!("cargo:warning=Copying local model from model/MobileNet-v3-Small.onnx");
                match std::fs::copy(&local_model, &model_path) {
                    Ok(_) => println!("cargo:warning=MobileNetV3 model copied successfully!"),
                    Err(copy_err) => {
                        println!("cargo:warning=Failed to copy local model: {}. Creating empty placeholder.", copy_err);
                        std::fs::write(&model_path, b"").ok();
                        println!("cargo:warning=AI mode will use fallback algorithm (pHash DCT)");
                    }
                }
            } else {
                println!("cargo:warning=Local model not found at model/MobileNet-v3-Small.onnx. Creating empty placeholder.");
                std::fs::write(&model_path, b"").ok();
                println!("cargo:warning=AI mode will use fallback algorithm (pHash DCT)");
            }
        }
    }
}

fn download_file(url: &str, path: &str) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write;
    
    let response = reqwest::blocking::get(url)?;
    let bytes = response.bytes()?;
    let mut file = std::fs::File::create(path)?;
    file.write_all(&bytes)?;
    
    Ok(())
}
