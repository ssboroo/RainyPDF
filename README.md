# RAINY PDF

<img src="apps/desktop/src-ui/public/logo.png" width="88" alt="RAINY PDF">

[Paperbat](https://github.com/TargetZero1/paperbat/tree/1db8bf10948f001447c32a68a687d5e1ef425a5e) дээр суурилсан, компьютер дээр интернэтгүй ажиллах PDF засварлагч. Үндсэн хэл нь монгол, анхны загвар нь цагаан.


## Баримтын засварлагч

[Workspace](Cargo.toml)-ийн хувилбар 1.2.2. [Засварлагч](apps/desktop/src-ui/src/components/document_studio.rs)-т давхарласан объектуудаас сонгох, вектор зам болон наалттай тэмдэглэлтэй ажиллах боломж нэмэгдсэн. Өөрчилсөн хувилбараа тусад нь хадгалж, дахин нээгээд шалгаарай.

## Хэрэглэх

- **Ctrl+O** дарж баримт нээх эсвэл цонх руу чирж оруулна.
- **Бүх хэрэгсэл** хэсгээс файл нэгтгэх, хуваах, зураг оруулах, шахах, хамгаалах, гарын үсэг зурах болон хөрвүүлэх үйлдлийг сонгоно. **Ctrl+K** дарж команд хайна.
- **Ctrl+S** дарж хадгална. **Ctrl+Shift+S** дарж өөр нэрээр хадгална.
- Хэл солихын өмнө баримтуудаа хадгалж хаана. Дээд цэсний **MN / EN** сонголтыг солиход цонх дахин ачаалж, хэлний сонголтыг хадгална. Хажуугийн товчоор цайвар, бараан горимыг солино.

## Суулгах

GitHub Actions-ийн амжилттай дууссан ажлын **Artifacts** хэсгээс өөрийн системийн ZIP багцыг татаж задлаарай. Багц доторх SHA-256 утгыг суулгагчийнхтай тулгана.

- **Windows x64** — `RAINY-PDF-Windows-x64` багцын `RAINY-PDF-Setup-x64.exe` файлыг ажиллуулна. Суулгагч нь тухайн хэрэглэгчийн хавтаст суулгаж, шаардлагатай үед Microsoft WebView2-г суулгана. Програмыг бүрэн хаахдаа **Цэс → RAINY PDF-ээс гарах** командыг ашиглана.
- **macOS** — `RAINY-PDF-macOS-Universal` багцын `RAINY-PDF-Universal.dmg` файлыг нээгээд RAINY PDF-ийг Applications хавтас руу чирнэ. Apple Silicon болон Intel-д зориулсан багц.
- **Баталгаажуулалт** — Windows суулгагчид нийтлэгчийн сертификат оруулаагүй. macOS багцад дотоод гарын үсэг ашигладаг. Developer ID болон Apple-ийн нотариатын баталгаа байхгүй. Системийн хамгаалалтын анхааруулгыг алгасахгүй байхыг зөвлөж байна.

## Эх кодоос бүтээх

Rust 1.92 буюу түүнээс шинэ хувилбар, Node.js, Trunk болон Tauri 2-ын системийн хамаарлууд хэрэгтэй. Төслийн үндсэн хавтсаас дараах командуудыг ажиллуулна.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk --version 0.22.2
npm install --global @tauri-apps/cli@2
cargo test -p pdf-core -p paperbat-cli
```

### Windows

Visual Studio C++ Build Tools, NSIS 3 болон PowerShell 7 шаардлагатай. Бүтээх үед WebView2-ийн суулгагчийг Microsoft-оос татаж гарын үсгийг шалгана.

```powershell
Set-Location apps/desktop
tauri build --no-bundle
Set-Location ../..
pwsh -File packaging/windows/build.ps1 -SkipTest
```

Үр дүнг `dist-windows` хавтсаас авна. GitHub Actions дээр тусгаарласан Windows орчинд суулгах, монгол нүүр хуудсыг нээх, устгах туршилтыг ажиллуулна.

### macOS

Xcode-ийн командын мөрийн хэрэгслүүд шаардлагатай.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bash packaging/macos/build.sh
```

Үр дүнг `dist-macos` хавтсаас авна. Скрипт нь хоёр архитектур, дотоод гарын үсэг болон DMG файлын бүрэн бүтэн байдлыг шалгана.

## Хэл ба нийцтэй байдал

Үндсэн цонхны орчуулгыг [mn.tsv](apps/desktop/src-ui/mn.tsv) болон [i18n.rs](apps/desktop/src-ui/src/i18n.rs) файлуудад хадгална. PDF-д шинээр оруулах текст, тамга, усан тэмдэгт монгол үсэг бүхий [DejaVu Sans](crates/pdf-core/fonts/LICENSE.txt) фонтын хэсгийг ашиглана. Одоо байгаа текстийг засахад эх баримтын фонт нөлөөлнө.

Командын мөр, MCP, зарим техникийн алдаа, жишээ баримт болон хөгжүүлэгчийн материал англи хэлээр үлдсэн. Системийн тавиурын цэс монгол хэлтэй. Энэ хувилбар өмнөх Python төслийг орлоно. [Өмнөх эх код](https://github.com/ssboroo/RainyPDF/tree/backup/pre-paperbat-d24664c).

## English

RAINY PDF is an offline desktop editor based on Paperbat. Close all document tabs and choose **EN** in the top bar to switch the interface to English. The selection persists across restarts. The commands above build the desktop app from source.

[MIT лиценз](LICENSE) · TargetZero1 болон Paperbat төслийн оролцогчид
