# RAINY PDF

<img src="apps/desktop/src-ui/public/logo.png" width="88" alt="RAINY PDF">

[Paperbat](https://github.com/TargetZero1/paperbat/tree/1db8bf10948f001447c32a68a687d5e1ef425a5e) дээр суурилсан, компьютер дээр интернэтгүй ажиллах PDF засварлагч. Үндсэн хэл нь монгол, анхны загвар нь цагаан.

## Хэрэглэх

- **Ctrl+O** дарж баримт нээх эсвэл цонх руу чирж оруулна.
- **Бүх хэрэгсэл** хэсгээс файл нэгтгэх, хуваах, зураг оруулах, шахах, хамгаалах, гарын үсэг зурах болон хөрвүүлэх үйлдлийг сонгоно. **Ctrl+K** дарж команд хайна.
- **Ctrl+S** дарж хадгална. **Ctrl+Shift+S** дарж өөр нэрээр хадгална.
- Хэл солихын өмнө баримтуудаа хадгалж хаана. Дээд цэсний **MN / EN** сонголтыг солиход цонх дахин ачаалж, хэлний сонголтыг хадгална. Хажуугийн товчоор цайвар, бараан горимыг солино.

## Эх кодоос бүтээх

Rust 1.92 буюу түүнээс шинэ хувилбар болон Tauri 2-ын системийн хамаарлууд хэрэгтэй. Windows дээр Visual Studio C++ Build Tools болон WebView2 шаардлагатай.

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk tauri-cli
cargo test -p pdf-core -p paperbat-cli
cd apps/desktop/src-ui
cargo check --target wasm32-unknown-unknown
cd ../src-tauri
cargo tauri build
```

Шинэ лого, хажуугийн зураг, толгой баннер бүхий Windows NSIS суулгагчийг төслийн үндсэн хавтасны `target/release/bundle` дотроос авна.

## Хэл ба нийцтэй байдал

Үндсэн цонхны орчуулгыг [mn.tsv](apps/desktop/src-ui/mn.tsv) болон [i18n.rs](apps/desktop/src-ui/src/i18n.rs) файлуудад хадгална. PDF-д шинээр оруулах текст, тамга, усан тэмдэгт монгол үсэг бүхий [DejaVu Sans](crates/pdf-core/fonts/LICENSE.txt) фонтын хэсгийг ашиглана. Одоо байгаа текстийг засахад эх баримтын фонт нөлөөлнө.

Командын мөр, MCP, зарим техникийн алдаа, жишээ баримт болон хөгжүүлэгчийн материал англи хэлээр үлдсэн. Системийн тавиурын цэс монгол хэлтэй. Энэ хувилбар өмнөх Python төслийг орлоно. [Өмнөх эх код](https://github.com/ssboroo/RainyPDF/tree/backup/pre-paperbat-d24664c).

## English

RAINY PDF is an offline desktop editor based on Paperbat. Close all document tabs and choose **EN** in the top bar to switch the interface to English. The selection persists across restarts. The commands above build the desktop app from source.

[MIT лиценз](LICENSE) · TargetZero1 болон Paperbat төслийн оролцогчид
