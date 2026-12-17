# Thư viện nền trong PHO Typeset

**English:** [LIBRARIES.en.md](LIBRARIES.en.md)

**Cập nhật:** 2026-12-17. Những gì đang dùng từ `storytold/craft-libs` và egui fork, những gì có
thể dùng sau, và điều kiện.

## 1. Đang dùng (pin trong `Cargo.toml` của workspace)

| Thành phần (bí danh) | Rev | Dùng cho |
|---|---|---|
| `egui`/`eframe` (fork storytold) | `b977090` | Nền UI; **không** thêm egui/eframe từ crates.io |
| `winit` (fork storytold) | `a517b38` | Cửa sổ |
| `pho-ui` (package `craft-ui`) | craft-libs `39c7c75` | Runtime, nút, badge, `IconButton`, `DialogHost`, `paint_icon`, app icon set |
| `pho-theme` (package `craft-theme`) | `39c7c75` | Token màu (`theme.rs` đọc theme mặc định của bộ theme) |
| `pho-i18n`, `pho-i18n-build` (package `craft-i18n`, `craft-i18n-build`) | `39c7c75` | Catalog tiếng Anh/tiếng Việt |
| `pho-behavior`, `pho-host`, `pho-window` (package `craft-*`) | `39c7c75` | `IconId`, host, cửa sổ |
| `pho-svg` (package `craft-svg`, feature `draw`) | craft-libs `39c7c75` | Dựng icon cửa sổ/taskbar từ SVG |
| `pho-pdf` (package `craft-pdf`) | craft-libs `39c7c75` | Render và trích chữ PDF (hayro); bản vá `hayro`/`vello` nằm trong workspace |

Trong `Cargo.toml` của workspace, crate upstream `craft-*` được đặt bí danh thành `pho-*`
(`pho-ui = { package = "craft-ui", ... }`) để mã dùng `pho_*`; tên package gốc vẫn giữ trong
`Cargo.lock`, `NOTICE` và `ATTRIBUTION.md`.

Các dependency ghim khác trong workspace: `retex` `=2.10.4` (backend thử nghiệm), `page_validation` `=0.14.1` (kiểm PDF/A, PDF/UA), `diffy` `0.4` (merge ba nhánh), `ropey` `1.6` (chỉ test của engine), `ctrlc` `3.5` (CLI).

Mọi crate craft-libs ở cùng một rev từ 2026-11-29 (trước đó `craft-pdf` ở `33be356`); đã kiểm
tra bằng toàn bộ test, build mẫu qua CLI và ảnh chụp khung PDF. Dời rev là một thay đổi riêng.

## 2. Ứng viên (chưa dùng)

| Crate | Thay cho / để làm | Điều kiện |
|---|---|---|
| `craft-proof` | Chính tả cục bộ thay `aspell` | Có từ điển, tích hợp i18n |
| `craft-ai-core`, `craft-ai` | Adapter AI trong app | Pin được và có hợp đồng consent tương đương |
| `craft-atomic` | Ghi atomic tự viết | Không đổi hành vi lưu |
| `craft-keymap`, `craft-menu` | Phím tắt và menu viết tay | Cần catalog lệnh |
| `craft-settings` | `ui.json` tự viết | Migration cài đặt hiện có |
| `craft-control`, `craft-mcp*` | Automation/MCP | Mọi hành động UI là lệnh engine |
| `craft-browse` | Thumbnail/recent trên dashboard | Có thể tự làm trước (UI-PLAN P5) |
| `craft-design-lint`, `craft-xtask` | `scripts/ui-check.sh` | Chạy được với rev đang pin |

## 3. Cloud — không dùng

`craft-libs` có `craft-cloud` (hợp đồng), `craft-cloud-local`, `craft-cloud-ui`,
`craft-suite-account`, `craft-esign`. Không crate nào được pin. PHO Typeset là local-first, một
người dùng; dùng cloud cần provider thật, tài khoản và quyết định phạm vi mới. Nếu một ngày mở lại:
spike `craft-cloud` + `craft-cloud-local` trên thư mục cục bộ trước, provider thật sau.

## 4. Không phù hợp

Các crate media, CAD, office và định dạng file khác của craft-libs không liên quan tới soạn
LaTeX/Typst. `craft-latex`/`craft-math` không thay TeX engine (quyết định A1 trong
[ARCHITECTURE.vi.md](ARCHITECTURE.vi.md)).
