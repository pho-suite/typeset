# Quy trình Secure SDLC và AgentDLC

**English:** [SECURE-SDLC.en.md](SECURE-SDLC.en.md)

**Cập nhật:** 2026-12-17. Cách PHO Typeset đảm bảo chất lượng và bảo mật cho mọi thay đổi, dù do
người hay agent viết. Threat model và abuse case ở [SECURITY.vi.md](SECURITY.vi.md).

## 1. Nguyên tắc

- Mọi thay đổi đi qua cùng một bộ gate máy móc và ma trận duyệt theo **risk class**.
- Agent là contributor không tin cậy: quyền tối thiểu, không tự duyệt/merge/publish, phải chứng minh
  bằng output lệnh thật.
- Reviewer độc lập: người khác hoặc agent khác với context sạch, nhận diff, không nhận kết luận của
  author.
- Gate fail-closed: thiếu công cụ hoặc thiếu bằng chứng thì dừng, không đoán.

## 2. Risk class

| Class | Phạm vi | Gate thêm |
|---|---|---|
| **R0** | docs, comment, test, UI cosmetic, i18n | gate thường |
| **R1** | logic nội bộ engine/UI không chạm trust boundary | gate thường + 1 review |
| **R2** | `crates/project`, `crates/build`, `crates/setup`, `crates/tex`, `crates/mcp`, `engine` nhánh AI/Git/zip/recovery, `comments_store`/`snippets_store`/`settings`/`workspace`, `scripts/`, `.github/` | plan duyệt, threat-check 4 câu, negative/abuse test, review độc lập, `cargo deny`, human CODEOWNERS |
| **R3** | dependency/rev/SHA-256 manifest, workflow CI/release, ký/phát hành, quyền hoặc xác nhận build | chỉ human; PR riêng; không gộp thay đổi thường |

## 3. Secure SDLC — các giai đoạn

### 3.1. Intake
- Issue/PR ghi risk class và 4 câu threat-check cho R2+:
  1. Đầu vào không tin cậy là gì?
  2. Nó có thể đi ra ngoài project/tiến trình/dữ liệu không?
  3. Người dùng có thể mất dữ liệu hoặc bị lộ bí mật không?
  4. Test nào chứng minh chặn được?

### 3.2. Design
- Bất biến ở [SECURITY.vi.md](SECURITY.vi.md) §3 là checklist thiết kế.
- Một helper cho mỗi cơ chế: containment trong `crates/project`, ghi atomic dùng chung, spawn process
  qua `build::run`, offset có đơn vị (byte/char) rõ ràng.
- Quyết định bảo mật mới ghi vào bảng quyết định của [ARCHITECTURE.vi.md](ARCHITECTURE.vi.md) §7.

### 3.3. Development
- Chuẩn hiện có: `forbid(unsafe)`, clippy deny `unwrap_used`/`expect_used`, `scripts/ui-check.sh`
  ratchet, chuỗi qua `i18n::t`. Không thêm `#[allow]` mới để né lint; nếu bắt buộc, ghi lý do trong
  PR và giữ số `#[allow]` không tăng.
- Bug fix có regression test tái hiện lỗi trước khi sửa. Bug bảo mật/biên thêm test âm tính (mục 4
  của SECURITY).
- Không trộn trong cùng PR: đổi pin dependency, sửa CI/release, nới trust/sandbox, xoá test.

### 3.4. Verification
- Gate bắt buộc: `./scripts/ui-check.sh` (màu thô, ratchet UI, i18n, fmt, clippy `-D warnings`,
  `cargo test --workspace`), `python3 -I scripts/check-msrv.py`, `cargo deny check`.
- `./scripts/security-check.sh` gói các bước trên cho CI và agent.
- Đụng build/CLI: chạy thêm `pho-typeset-cli build/diagnose/bib sample/*` khi máy có TeX/Typst.
- Fuzz/property cho parser và coverage floor cho crate R2 là việc mở rộng (chưa bật trong CI).
- Release cần smoke thủ công 3 OS theo UI-PLAN P0 (cài → mở → sửa/lưu → trust/build → PDF → thoát/mở
  lại), ghi rõ OS/package/toolchain.

### 3.5. Release
- `release.yml`: gate chạy `security-check.sh`; chỉ publish khi mọi job package 3 OS xanh.
- Đóng gói kèm license/attribution/`THIRD-PARTY-LICENSES.txt` và SHA-256; trạng thái chưa ký/notarized
  ghi trong release note. Tag không sửa lại.

### 3.6. Vận hành
- Báo lỗi bảo mật theo [`SECURITY.md`](../SECURITY.md): advisory riêng tư, xác nhận ≤ 72 giờ, bản vá
  trong preview ≤ 30 ngày khi xác nhận; công bố sau khi có bản vá.
- Dependency/advisory: `cargo deny check` trong CI; nâng rev là PR R3 riêng.

### 3.7. Rà soát định kỳ (hàng quý)
- Audit định kỳ (như PR #81/#82), cập nhật [SECURITY.vi.md](SECURITY.vi.md) §5, kiểm tài liệu khớp
  code, đo: số HIGH/MEDIUM mở, thời gian đóng, số `#[allow]`, phủ test crate R2.

## 4. AgentDLC

### 4.1. Vòng đời 7 bước

| Bước | Ai | Việc | Gate |
|---|---|---|---|
| 0. Cấu hình | Human | `CLAUDE.md`; quyền tối thiểu: mạng khi cần, không đọc/echo secret, không tự publish/tag | session xanh |
| 1. Nhận task | Human/agent | Issue/PR nêu mục tiêu, risk class, acceptance, file dự kiến, điều cấm | risk class được gán |
| 2. Kế hoạch | Agent | Invariant liên quan, test thêm (positive + negative), rollback; R2+ kèm 4 câu threat-check | human duyệt cho R2+ |
| 3. Thực thi | Agent | Diff nhỏ, tái dùng helper, regression-first, không scope creep, không đổi dep/CI | chỉ chạm phạm vi |
| 4. Tự kiểm | Agent | Chạy `./scripts/security-check.sh` + CLI smoke nếu đụng build; dán output thật vào PR | toàn bộ xanh + evidence |
| 5. Review đối kháng | Agent khác (context sạch) hoặc human | Săn: byte/char offset, containment/TOCTOU/symlink/FIFO, atomic, kill process tree, cap, i18n, docs sync, `#[allow]` mới | 0 finding HIGH/MEDIUM |
| 6. Duyệt & merge | Human | CODEOWNERS cho R2/R3; PR template đủ risk/evidence; commit attribution; squash merge; không auto-merge | R0/R1: 1 review; R2: human + independent; R3: human-only |
| 7. Sau merge | Human/agent | Cập nhật docs cùng thay đổi hành vi, release note, ghi `docs/reviews/` nếu phát hiện lỗi quy trình | checklist đóng |

### 4.2. Điều cấm với agent

- Tự merge, tag, publish, đổi pin dependency/rev/CI khi chưa được duyệt R3.
- Sửa/xoá test để pass, thêm `#[allow]` để né lint, tắt ratchet/màu/i18n guard.
- Tắt confirm trust, `-shell-escape` gate, sandbox retex, roots MCP hoặc giới hạn kích thước.
- Ghi key/secret vào file, log, commit hoặc prompt gửi dịch vụ ngoài.
- Chạy script tải từ mạng (`curl | sh`) hoặc build project không tin cậy.
- Tuyên bố đã kiểm chứng khi không có output lệnh trong PR.

### 4.3. Vai trò

- **Author agent**: làm task, chạy gate.
- **Reviewer agent**: chỉ đọc diff + mô tả, không sửa file; trả finding có file:line và kịch bản.
- **Human maintainer**: duyệt R2/R3, giữ quyền merge/tag/advisory, chạy release smoke.

### 4.4. Mẫu PR

Dùng `.github/pull_request_template.md`: risk class, threat-check, mô tả, bằng chứng lệnh, tài liệu
cập nhật, rollback/theo dõi.
