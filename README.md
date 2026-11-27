# MiniPlayer — widget nghe nhạc YouTube

Widget nhỏ nổi trên màn hình, giao diện ARCHIVE Audio Deck.
Lõi viết bằng **Rust (Tauri 2)**, giao diện vẫn là HTML/CSS/JS như bản cũ.

## Có gì trong này

```
miniplayer-tauri/
├─ src/                    giao diện
│  ├─ index.html           toàn bộ UI + phần điều khiển YouTube
│  └─ fonts/               Chakra Petch + Inter nhúng sẵn
├─ src-tauri/              lõi Rust
│  ├─ src/main.rs          cửa sổ, ghim, đổi cỡ, menu chuột phải, nhớ trạng thái
│  ├─ build.rs             khai báo lệnh của app để sinh quyền
│  ├─ tauri.conf.json      cấu hình app và đóng gói
│  ├─ capabilities/        quyền gọi lệnh
│  └─ icons/               icon app (.ico cho Windows)
└─ .github/workflows/build-windows.yml   build exe tự động trên GitHub
```

## Build ra file .exe

### Cách 1 — GitHub Actions (không cần cài gì trên máy)

1. Đẩy thư mục này lên một repo GitHub.
2. Vào tab **Actions**, chọn **Build Windows**, bấm **Run workflow**.
3. Chờ khoảng 5–10 phút, tải file trong mục **Artifacts**.

Trong đó có 2 file:
- `MiniPlayer.exe` — bản chạy thẳng, không cần cài.
- `MiniPlayer_1.2.0_x64-setup.exe` — bản cài đặt, tự thêm vào Start Menu.

### Cách 2 — Build trên máy Windows

Cần cài trước:
- [Rust](https://rustup.rs) (chọn bản mặc định `stable-msvc`)
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) — tick **Desktop development with C++**

Rồi chạy trong thư mục `miniplayer-tauri`:

```powershell
cargo install tauri-cli --version "^2" --locked
cargo tauri build
```

Kết quả:
- `src-tauri/target/release/miniplayer.exe` — bản chạy thẳng
- `src-tauri/target/release/bundle/nsis/` — bản cài đặt

Windows 10 và 11 đã có sẵn WebView2 nên chạy được ngay.

## Cách dùng

| Thao tác | Tác dụng |
|---|---|
| Bấm nhãn **YT-MUSIC** | Mở ô dán link, Enter để phát, Esc để đóng |
| Nút tròn cam | Phát / tạm dừng |
| Nút trái / phải | Bài trước / bài sau |
| Nút trộn, nút lặp | Bật tắt phát ngẫu nhiên và lặp lại |
| Thanh âm lượng | Kéo, hoặc lăn chuột trên khung âm lượng |
| Thanh tiến trình | Bấm hoặc kéo để tua |
| Đèn LED cạnh **ARCHIVE** | Đổi màu nhấn |
| Núm xoay hông phải | Ghim / bỏ ghim luôn nổi trên cùng |
| **Chuột phải** | Menu đổi cỡ, ghim, thoát |
| **Ctrl + lăn chuột** | Phóng to / thu nhỏ widget (60%–200%) |
| Kéo chữ ARCHIVE hoặc mép dưới | Di chuyển cửa sổ |

Màu nhấn, âm lượng, link bài cuối, cỡ widget và vị trí cửa sổ đều được nhớ cho lần mở sau.

## Ghi chú kỹ thuật

- Giao diện được phục vụ qua `http://localhost:47831` thay vì mở thẳng từ ổ đĩa,
  vì YouTube từ chối phát khi trang không có origin hợp lệ. Cổng cố định để
  `localStorage` còn nguyên giữa các lần mở app.
- Vì giao diện chạy qua localhost nên Tauri coi đó là nguồn ngoài. Mỗi lệnh
  của app phải được khai báo trong `build.rs` và cấp quyền trong
  `capabilities/default.json` cùng phần `CapabilityBuilder` ở `main.rs`.
- Dải phổ nhạc là hiệu ứng trang trí. YouTube không cho app đọc dữ liệu âm
  thanh thật từ trình phát nhúng.
