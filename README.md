# Claude Code skills — brainstorm-pro / ck-plan / cook / routing-bug-fixes-to-cook

English readers: see [README.en.md](README.en.md) for the install part.

Bộ skill thiết kế → lập kế hoạch → triển khai cho Claude Code, kèm các subagent mà chúng dispatch.

## Cài đặt

```bash
git clone git@github.com:dphong1995/skills.git ~/.claude/skills-repo
bash ~/.claude/skills-repo/install.sh
```

`bash install.sh` mở menu để tick mục cần cài (cần terminal). Chỉ `skills` được tick sẵn. Vị trí clone không
quan trọng (script tự dò đường dẫn của chính nó) — `~/.claude/skills-repo` chỉ là mặc định gợi ý.
Lần `--update` đầu tiên sau khi nâng cấp từ bộ cài cũ chưa có file lựa chọn: hiện menu chỉ tick `skills` (không có terminal thì thoát mã 2); hãy chọn mục một lần, ví dụ `bash install.sh --only skills,subagent,vietnamese,compact,org-skills`.

| Mục | Cài gì | Vào đâu | Mặc định |
|---|---|---|---|
| `skills` | 4 skill + 19 agent + khối quy tắc `web-pages` và `worktrees` + tool todo + hook `guard-commit-tree` (`settings/skills.json`) | `~/.claude/skills/`, `~/.claude/agents/`, `~/.claude/hooks/`, `~/.claude/CLAUDE.md`, `~/.claude/settings.json` | tick |
| `subagent` | khối quy tắc `subagent-models` + hook `subagent-context-guard` (nên cài cùng `cook`) | `~/.claude/hooks/`, `~/.claude/CLAUDE.md`, `~/.claude/settings.json` | không |
| `vietnamese` | khối quy tắc `language` + hook `reply-language` + `language: "vietnamese"` | `~/.claude/hooks/`, `~/.claude/CLAUDE.md`, `~/.claude/settings.json` | không |
| `compact` | mod `main-context-compact` + `CLAUDE_CODE_PLUGIN_DIRS` | `~/.claude/mods/`, `~/.claude/settings.json` | không |
| `org-skills` | `skillOverrides` tắt các skill org không dùng cho code | `~/.claude/settings.json` | không |
| `chrome-devtools` | MCP `chrome-devtools` ở scope user (`mcp/chrome-devtools.json`, qua `claude mcp add-json`) + hook `chrome-no-focus` + khối quy tắc `chrome-devtools`; Claude điều khiển được Chrome đang đăng nhập của bạn (xem mục "Chrome DevTools MCP") | `~/.claude.json` (do `claude` CLI ghi), `~/.claude/hooks/`, `~/.claude/CLAUDE.md`, `~/.claude/settings.json` | không |
| `cmux` | settings của cmux (`cmux/install.sh`) | `~/.config/cmux/`, `~/Library/Application Support/com.cmuxterm.app/` | không |
| `hud` | OMC HUD (`hud/install.sh`) | `~/.claude/hud/`, `~/.claude/settings.json` | không |
| `widget` | widget ClaudeSessions: cài bản release ghim trong `claude-sessions/release.lock` sau khi kiểm (SHA-256, `codesign`, bundle id) rồi thay app đang chạy; chưa có `release.lock` thì bỏ qua widget, báo `widget: no release pinned` (cần macOS) | `~/Applications/ClaudeSessions.app` | không |
| `auto-approve` | hook `PermissionRequest` `auto-approve`: tự duyệt lệnh Bash của phiên bypass, công tắc mặc định tắt (xem "Settings và hook") | `~/.claude/hooks/`, `~/.claude/settings.json` | không |

Cờ dòng lệnh (lỗi cách dùng thoát với mã 2 và không cài gì):

- `bash install.sh --list`: in các mục rồi thoát.
- `bash install.sh --only a,b`: cài đúng các mục này (cộng vào lựa chọn đã nhớ).
- `bash install.sh --all`: cài cả 10 mục.
- `bash install.sh --update`: cài lại lựa chọn đã nhớ.

Lựa chọn được nhớ trong `~/.claude/.skills-repo-selection` (mỗi dòng một tên mục). Bỏ tick một mục ở lần
cài sau **không gỡ gì khỏi máy**, chỉ là lần này không cài nó; muốn gỡ thì xoá tay (xem từng mục bên dưới).

`install.sh` copy nội dung vào `~/.claude/skills/`, `~/.claude/agents/`, `~/.claude/hooks/` và `~/.claude/mods/`, ghi
các khối quy tắc `claude-md/` vào `~/.claude/CLAUDE.md` (xem mục "Quy tắc luôn bật") và trộn các
`settings/<mục>.json` vào `~/.claude/settings.json` (xem mục "Settings và hook").

File cùng tên đang có sẵn sẽ được **chuyển vào `~/.claude/backups/skills-install-<timestamp>/`**
trước khi ghi đè, không bị xoá. Skill/agent khác không nằm trong repo này thì không bị đụng tới.

Khởi động lại Claude Code sau khi cài.

### Chrome DevTools MCP

Mục `chrome-devtools` không được tick sẵn: server chạy với `--autoConnect`, tức Claude điều khiển chính Chrome đang
chạy của bạn, với mọi phiên đăng nhập trong đó. Chỉ cài khi bạn chấp nhận điều này.

- Trên máy mới còn một bước làm tay: mở `chrome://inspect/#remote-debugging` trong Chrome và bật remote debugging.
- Installer không tự sửa `~/.claude.json`, mà gọi `claude mcp`. Entry đã giống thì giữ nguyên; khác thì lưu entry cũ vào
  `~/.claude/backups/skills-install-<timestamp>/chrome-devtools-mcp.json` rồi thay (thêm lỗi thì đặt lại entry cũ).
  Không có `claude` trên PATH thì phần MCP nằm ở mục `Skipped:` kèm lệnh để chạy tay, các phần còn lại vẫn được cài.
  `claude mcp` không theo `CLAUDE_HOME` (installer cảnh báo).
- Nếu `~/.claude/CLAUDE.md` đã có mục `## Chrome DevTools MCP` viết tay giống hệt khối quy tắc thì bản viết tay được gỡ
  để quy tắc không lặp hai lần; khác nội dung thì giữ lại và cảnh báo.
- Gỡ: `claude mcp remove -s user chrome-devtools`; xoá `~/.claude/hooks/chrome-no-focus.mjs`, nhóm hook của nó trong
  `~/.claude/settings.json` và khối `<!-- skills-repo: chrome-devtools -->` trong `~/.claude/CLAUDE.md`; rồi bỏ dòng
  `chrome-devtools` trong `~/.claude/.skills-repo-selection` để `--update` không cài lại.

Cập nhật:

```bash
cd ~/.claude/skills-repo && git pull && bash install.sh --update
```

Đây là chế độ **copy**, không phải symlink — `git pull` xong phải chạy lại `install.sh` thì thay đổi
mới có hiệu lực.

## Ngôn ngữ

Không cài `vietnamese` thì spec, plan và các trang (phỏng vấn, duyệt) theo ngôn ngữ của người dùng, còn chrome
của trang (nút, nhãn, hướng dẫn) là tiếng Anh. Cài `vietnamese` thì như trước: mọi tin nhắn cho người dùng bằng
tiếng Việt. Trang tự chọn `vi` hoặc `en` theo khoá `language` trong `~/.claude/settings.json` (bỏ dấu, viết
thường, chứa `viet` hoặc bằng `vi` → `vi`; còn lại, hoặc không đọc được file → `en`); `--lang vi|en` ép một
ngôn ngữ. Câu trả lời gửi ngược từ trang luôn dùng nhãn tiếng Anh (`Pick:`, `Note:`, `Decision: Approve`, ...)
dù trang hiển thị tiếng gì.

## Dùng trang từ iPhone

Khi Remote Control đang kết nối, Claude gửi vào chat một link mở được trang phỏng vấn, trang duyệt hoặc tài liệu chỉ
đọc trên iPhone, kèm link cho Mac. Bạn trả lời, bấm Gửi và Claude chạy tiếp. Trong lúc trang chờ, `tailscale serve`
đưa nó vào mạng Tailscale riêng của bạn; không dùng `tailscale funnel`, nên trang không mở ra internet.

### Cài đặt

`install.sh` không cài Tailscale, bạn tự làm một lần:

1. Mac: cài Tailscale bản **Standalone** (tải từ trang của Tailscale) rồi đăng nhập.
2. iPhone: cài app Tailscale, đăng nhập **cùng tài khoản** và bật VPN.
3. Trong trang admin của Tailscale, mục DNS: bật **MagicDNS** và **HTTPS Certificates**.
4. Cài bản skill mới: `bash install.sh --only skills`.

### Chọn chế độ

- Mặc định: Remote Control đang kết nối thì dùng link cho điện thoại, không thì mở trên Mac như thường.
- Nhắn "mở trang" hoặc "đang ở Mac" để mở trên Mac; nhắn "đang dùng điện thoại" để nhận link. Lựa chọn giữ đến hết
  phiên hoặc đến khi bạn nói khác. Trang đang chờ được phục vụ lại theo chế độ mới.

### Giới hạn

- iPhone chỉ chạy một VPN một lúc: đang bật VPN công ty thì link không mở được.
- Gói Personal của Tailscale chỉ cho mục đích phi thương mại; dùng cho việc công ty thì xem lại điều khoản.
- Chứng chỉ HTTPS làm tên máy Mac (kèm tên tailnet) nằm trong sổ chứng chỉ công khai.
- Mac phải thức: Mac ngủ thì phiên Claude và trang đều dừng.
- Thiết bị khác trong cùng tailnet cũng tới được cổng này; lớp bảo vệ còn lại là mã ngẫu nhiên trong link.

### Khi link không mở

- Trên iPhone: bật VPN Tailscale, tắt VPN khác, kiểm tra Mac còn thức. Vẫn không được thì nhắn để Claude hỏi trong chat.
- Claude báo không tạo được link và hỏi trong chat: dòng lý do nói thiếu gì (chưa cài, chưa đăng nhập, chưa bật
  MagicDNS hoặc HTTPS Certificates). Sửa xong, trang kế tiếp tự thử lại. Link đầu tiên trên máy phải xin chứng chỉ,
  có thể mất đến 45 giây.
- `tailscale serve` còn sót (ví dụ script bị `SIGKILL`) hoặc báo lỗi vì cấu hình cũ: chạy `tailscale serve reset`.
  **Lệnh này xoá mọi cấu hình serve trên máy**, kể cả những cái bạn tự đặt cho việc khác. Không có lệnh `tailscale`
  trong `PATH` thì dùng `TAILSCALE_BE_CLI=1 /Applications/Tailscale.app/Contents/MacOS/Tailscale serve reset`.
  Nên chạy ngay: cấu hình còn sót sẽ đưa bất kỳ chương trình nào trên máy sau này dùng lại đúng cổng đó vào mạng
  Tailscale của bạn.

## Quy tắc luôn bật trong `~/.claude/CLAUDE.md`

Mỗi file `claude-md/<tên>.md` là một khối quy tắc mà `install.sh` giữ trong `~/.claude/CLAUDE.md`
của máy, giữa hai dòng `<!-- skills-repo: <tên> -->` và `<!-- /skills-repo: <tên> -->`: chưa có
thì thêm vào cuối file, có rồi thì thay đúng đoạn giữa hai dòng đó; phần còn lại của file giữ
nguyên, và file cũ được sao lưu vào `~/.claude/backups/skills-install-<timestamp>/` trước khi ghi.
Khối nằm trong CLAUDE.md riêng của máy, không nằm trong repo dự án nào, nên không ảnh hưởng ai pull
code về. Sửa quy tắc trong repo (`claude-md/`) chứ không sửa trong CLAUDE.md: lần cài sau sẽ ghi đè
đoạn giữa hai dòng đánh dấu.

- `web-pages.md` (mục `skills`): câu hỏi cho người dùng đi trang phỏng vấn HTML; file Markdown đưa người dùng đọc
  hoặc duyệt (spec, thiết kế của cook, plan, draft ticket, báo cáo) mở bằng trang web dựng từ file
  md (`render-interview.mjs <file.md> … --serve | --open`). Khi Remote Control đang kết nối, bạn đang dùng điện thoại hoặc
  không tạo được link thì làm theo `references/phone.md` (xem "Dùng trang từ iPhone").
- `worktrees.md` (mục `skills`): mỗi nhánh mới (ticket, feature, bug fix) ở mọi repo được tạo trong
  worktree `.worktrees/<ticket>` bằng `git worktree add`, cắt từ nhánh chính trên remote; chưa ignore
  thì ghi `.git/info/exclude` và commit dòng `.gitignore` trong worktree; deps theo CLAUDE.md của repo,
  không có thì copy theo `.worktreeinclude` (hoặc `.env*`) và symlink theo
  `worktree.symlinkDirectories` (hoặc `node_modules`); không tự xoá worktree. cook Step 3 tạo nhánh
  theo quy tắc này khi đang đứng trên nhánh mặc định (`main`/`master`) ở checkout chính, trừ khi
  CLAUDE.md của repo bảo commit thẳng lên đó (như skills-repo), hoặc khi rule của người dùng cấm commit
  lên nhánh hiện tại; nhánh feature hay linked worktree thì commit tại chỗ.
- `language.md` (mục `vietnamese`): mọi tin nhắn cho người dùng viết bằng tiếng Việt (cả dòng báo tiến độ, tin nhắn
  sau compact, khi chuyển tiếp tài liệu tiếng Anh); tiếng Anh chỉ ở memory, commit, prompt cho
  subagent, nội dung cho Jira/PR.
- `chrome-devtools.md` (mục `chrome-devtools`): Chrome DevTools MCP là công cụ trình duyệt duy nhất; mở trang ở nền
  (`background: true`), không `bringToFront`, xong thì đóng tab; file snapshot/screenshot để trong `plans/` đã gitignore
  của repo rồi xoá.
- `subagent-models.md` (mục `subagent`): subagent thực thi (executor, test-engineer, debugger, code-simplifier, writer,
  git-master, general-purpose làm việc) luôn chạy `model: "sonnet"`; subagent chỉ review (red-team,
  code-reviewer của cook, critic, architect, verifier, security-reviewer) chạy `model: "opus"`, kể cả
  khi skill ghi model khác. Báo cáo bắt đầu bằng `PARTIAL` thì giao phần còn lại cho agent mới (không
  `SendMessage` agent cũ); `PARTIAL` của `fork` giao cho agent không phải fork, kèm brief viết sẵn.

## Settings và hook

Mỗi mục có một mảnh `settings/<mục>.json` được trộn vào `~/.claude/settings.json` (cần `node`): khoá ở cấp cao nhất
được ghi đè (riêng `env` được trộn từng biến, biến khác của máy giữ nguyên), một nhóm hook được thêm nếu lệnh của nó chưa có cho event đó; phần còn lại của file giữ
nguyên, file cũ được sao lưu trước. Chạy lại `install.sh` không tạo hook trùng.

- Mục `vietnamese` (`settings/vietnamese.json`), `"language": "vietnamese"`: setting có sẵn của Claude Code, đưa ngôn ngữ trả lời vào system prompt.
- Mục `skills` (`settings/skills.json`), hook `PreToolUse` (matcher `Bash`) chạy `hooks/guard-commit-tree.mjs` (copy vào `~/.claude/hooks/`): chặn lệnh `git commit-tree` gõ tay (chữ nằm trong dấu nháy hoặc heredoc, ví dụ message commit, không bị coi là lệnh), bắt dùng `skills/cook/scripts/squash.mjs`. Tắt bằng `/hooks` hoặc xoá nhóm hook đó trong `~/.claude/settings.json`, và phải xoá luôn khỏi `settings/skills.json` của repo (như các hook khác).
- Mục `skills` (`settings/skills.json`), `env.CLAUDE_CODE_ENABLE_TODO_TOOLS: "1"`: bật các tool todo/task của Claude Code (`TaskCreate`, `TaskUpdate`,
  ...), mà các skill dùng để theo dõi từng mục checklist trong phiên.
- Mục `vietnamese` (`settings/vietnamese.json`), hook `Stop` chạy `hooks/reply-language.mjs` (copy vào `~/.claude/hooks/`): khi câu trả lời cuối là
  văn xuôi tiếng Anh (bỏ qua code, blockquote, đường dẫn; câu dưới 8 chữ bỏ qua), nó chặn một lần
  để Claude viết lại bằng tiếng Việt. Tắt bằng `/hooks` hoặc xoá nhóm hook đó trong
  `~/.claude/settings.json`, và xoá khỏi `settings/vietnamese.json` của repo (nếu không lần cài sau thêm lại).
- Mục `subagent` (`settings/subagent.json`), hook `PostToolUse` chạy `hooks/subagent-context-guard.mjs`: khi context của một subagent vượt ngưỡng
  (Sonnet 200k, Opus 300k) nó nhắc đúng một lần để subagent làm xong bước đang dở rồi trả báo cáo bắt
  đầu bằng `PARTIAL`; orchestrator giao phần còn lại cho agent mới. Main thread không bị đụng tới. Tắt
  bằng `/hooks` hoặc xoá nhóm hook đó trong `~/.claude/settings.json`, và phải xoá luôn khỏi
  `settings/subagent.json` của repo, vì `install.sh` chỉ thêm nhóm hook chứ không bao giờ xoá, nên chạy
  lại sẽ thêm nó trở lại. Test: `node --test 'hooks/tests/*.test.mjs'` (dạng thư mục lỗi trên Node 24).
- Mục `chrome-devtools` (`settings/chrome-devtools.json`), hook `PreToolUse` (matcher `new_page` và `select_page` của MCP
  `chrome-devtools`) chạy `hooks/chrome-no-focus.mjs`: ép `new_page` mở ở nền (`background: true`) và `select_page`
  không kéo tab lên trước (`bringToFront: false`), để Chrome không giành focus. Tắt bằng `/hooks` hoặc xoá nhóm hook đó
  trong `~/.claude/settings.json`, và phải xoá luôn khỏi `settings/chrome-devtools.json` của repo.
- Mục `auto-approve` (`settings/auto-approve.json`), hook `PermissionRequest` (matcher `Bash`, timeout 10 giây) chạy
  `hooks/auto-approve.mjs`: khi công tắc bật, phiên đang chạy bypass (kể cả subagent) không còn dừng chờ bạn bấm khi Claude
  Code hỏi quyền chạy lệnh Bash; hook cũng trả lời luôn yêu cầu đó trong Feed của cmux để không phải chờ hook của cmux.
  Công tắc **mặc định tắt**: là file `~/.claude/auto-approve/on` (có file là bật), bật/tắt trong `Cài đặt` của widget; cài mục
  này không tạo file đó. Lần duyệt gần nhất được ghi vào `~/.claude/auto-approve/last.json`.
  Luật `rm`: lệnh không có chữ `rm`/`rmdir` đứng riêng (không phân biệt hoa thường) thì duyệt. Có thì chỉ duyệt khi mọi
  đích là đường dẫn đầy đủ (`/…` hoặc `~/…`), không có `..`, biến, backtick, `\`, `{}`; `*`/`?` chỉ ở phần cuối; nằm trong
  `/private/tmp` hoặc `/tmp` (không phải chính nó, cũng không phải thư mục `.git`), hoặc sâu ít nhất 2 cấp dưới nhà
  (`~/a/b`) và không thuộc `~/Library`, thư mục ẩn của nhà. Ngoài `/tmp`, đường dẫn có phần nào tên `.git`, hoặc phần
  cuối là glob có thể khớp `.git` (`.*`, `.g*`, `*.git`, `?git`; `*` trơn thì được), đều bị hỏi. Đích không đọc được thì
  Claude Code hỏi như cũ, cũng như khi lệnh có `rm` kèm `xargs`, `gxargs`, `parallel`, `gparallel`, `watch`, `eval`, `ssh`,
  `fd`/`fdfind` (mọi dạng), `env -S`/`--split-string`, hoặc đích `~/…` trong lệnh có đổi `HOME` (gán, `+=`, `read`,
  `for`, `unset`).
  Lệnh xoá bằng cách khác (`find -delete`, script)
  không bị luật này chặn. Phiên không bypass, tool khác `Bash`, `AskUserQuestion` và duyệt plan không bị đụng tới.
  Phiên đang mở lúc cài có thể chưa nhận hook: vẫn bị hỏi thì mở lại phiên.
  Gỡ: xoá `~/.claude/hooks/auto-approve.mjs`, nhóm hook của nó trong `~/.claude/settings.json`, thư mục
  `~/.claude/auto-approve` và dòng `auto-approve` trong `~/.claude/.skills-repo-selection`.
- Mục `org-skills` (`settings/org-skills.json`), `"skillOverrides"`: tắt 38 skill `anthropic-skills:*` của org không dùng cho code (marketing, sales,
  RFP, regulatory, ...), vì danh sách skill được nhét vào context của mọi agent; danh sách rút từ khoảng
  30k xuống khoảng 21k ký tự, tức khoảng 2,3k token mỗi lượt gọi.
  Giữ lại 10 skill: `built-in-browser`, `chrome-browser`, `deep-research`, `docs`, `docx`,
  `google-workspace`, `pdf`, `pptx`, `skill-creator`, `xlsx`. Bật lại một skill bằng cách xoá dòng của nó
  trong `settings/org-skills.json` của repo rồi chạy `install.sh --only org-skills` (không sửa ở `~/.claude/settings.json`
  vì `install.sh` ghi đè khoá `skillOverrides`).
- Mục `compact` (`settings/compact.json`), mod `mods/main-context-compact` (nạp qua `env.CLAUDE_CODE_PLUGIN_DIRS`): tự compact context của main
  thread. Các ngưỡng so với con số HUD/status line (input + cache token của API), cao hơn `/context`
  khoảng 15–20k. Hết lượt mà context ≥ 300k thì compact (bỏ qua nếu bạn tự ngắt lượt); trước một request
  của main mà context ≥ 400k thì dừng lượt (kèm một dòng tiếng Việt), compact rồi gửi prompt CONTINUE để
  chạy tiếp (không gửi nếu giữa chừng bạn đã bắt đầu lượt mới); nếu ngay sau lần compact đó context vẫn
  ≥ 300k thì việc dừng lượt ở 400k bị tắt cho tới lần compact thành công kế tiếp của mod; hết lượt ở
  ≥ 200k mà bạn không gửi gì trong 55 phút thì compact trước khi cache 1 giờ hết hạn. Chỉ áp cho main
  thread, subagent vẫn dùng `subagent-context-guard`; phiên headless (`claude -p`) không bị đụng tới.
  Đổi các con số ở `/config` →
  main-context-compact (lưu trong `pluginConfigs` của `~/.claude/settings.json`). Tắt: xoá
  `CLAUDE_CODE_PLUGIN_DIRS` trong `~/.claude/settings.json` và trong `settings/compact.json` của repo,
  nếu không lần `install.sh` sau sẽ đặt lại. Muốn nạp thêm thư mục plugin khác thì thêm
  vào `env.CLAUDE_CODE_PLUGIN_DIRS` trong `settings/compact.json` của repo, ngăn cách bằng `:`, rồi chạy
  `install.sh --only compact` (giá trị chỉ sửa ở `~/.claude/settings.json` sẽ bị thay ở lần cài sau). Sau mỗi lần cập nhật
  Claude Code chạy `claude plugin validate ~/.claude/mods/main-context-compact` và
  `claude plugin test ~/.claude/skills-repo/mods/main-context-compact`.

## Đẩy thay đổi ngược lên repo

Nếu sửa skill trực tiếp ở `~/.claude/skills/`, copy ngược lại repo rồi commit:

```bash
cd ~/.claude/skills-repo
rsync -a --exclude '.DS_Store' ~/.claude/skills/{brainstorm-pro,ck-plan,cook,routing-bug-fixes-to-cook} skills/
rsync -a --exclude '.DS_Store' ~/.claude/agents/ agents/
git add -A && git commit -m "..." && git push
```

## Nội dung

```
skills/
├── brainstorm-pro/   Thiết kế feature: deep scout → Q&A từng vòng (tối đa 4 câu độc lập) trên trang HTML cục bộ → viết spec theo
│                     section → user duyệt trên trang web (góp ý từng mục; phím tắt trên các trang, `?` liệt kê)
│                     → gọi ck-plan. Phase 1 lưu snapshot Jira (Story/Epic), lập bảng truy vết AC và giao phần đọc code cho agent `explore` (Sonnet), luồng chính chỉ nhận báo cáo có `file:line` để bớt token; Phase 2 có thẻ phát lại và, với câu hỏi về cảm giác UI, một trang prototype sống có bộ chọn variant (lấy từ skill prototype của Emil Kowalski), Phase 5 có builder check. Luồng thiết kế nằm ở `references/design-flow.md`, dùng chung với cook. Gồm `assets/render-interview.mjs` + `assets/lib/` + `assets/page/`,
│                     `tests/`, `DEVELOPING.md`
├── ck-plan/          Lập kế hoạch: research → phân tích codebase → plan.md + phase-XX-*.md (mẫu và luật viết trong `references/plan-writing.md`; Global Constraints, Review Focus, Interfaces; tự kiểm plan)
│                     → tự động gọi cook
├── cook/             Triển khai: mỗi phase một subagent (phase nhỏ orchestrator tự làm), orchestrator commit sau mỗi phase → test → review theo kích thước diff (diff nhỏ 1 reviewer, diff lớn 2; thêm `security-reviewer` khi diff khớp mẫu nhạy cảm, thêm reviewer chỉ tìm bug khi diff > 400 dòng; thêm Runtime check do `verifier` chạy khi diff chạm đường dẫn trong mục `## Live check` của CLAUDE.md) → lỗi chặn được verifier xác minh trước khi sửa; lỗi có sẵn và plan bỏ sót vào mục Để bạn quyết → finalize: squash các commit của lần chạy thành một commit mỗi repo qua `scripts/squash.mjs`, có kiểm format message (bỏ qua nếu đã push), hỏi push
└── routing-bug-fixes-to-cook/
                      Cổng sau khi debug xong root cause: fix ≥ 3 file production, > 50 dòng
                      production (đếm gộp các repo) hoặc có nhiều cách sửa → gọi cook (Step 1 rút
                      gọn); nhỏ hơn → sửa thẳng

agents/               19 subagent definition mà cook/ck-plan gọi tới; tất cả đều chặn tool `Artifact` (`disallowedTools`)

hooks/                reply-language.mjs (Stop), subagent-context-guard.mjs (PostToolUse), guard-commit-tree.mjs (PreToolUse), chrome-no-focus.mjs (PreToolUse), auto-approve.mjs (PermissionRequest) và `tests/` của hook
                      (xem mục Settings và hook bên trên)

mods/                 main-context-compact: mod tự compact context của main thread (xem mục Settings và hook)

claude-md/            Khối quy tắc luôn bật, install.sh giữ trong ~/.claude/CLAUDE.md (xem mục bên trên)

settings/             7 mảnh settings, mỗi mục một file: skills.json, subagent.json, vietnamese.json,
                      compact.json, org-skills.json, chrome-devtools.json, auto-approve.json (xem mục Settings và hook)

mcp/                  Entry MCP mà install.sh đăng ký qua `claude mcp`: chrome-devtools.json

cmux/                 Settings của cmux (mục `cmux` của install.sh, xem mục cmux bên dưới)

hud/                  Statusline OMC HUD (mục `hud` của install.sh, xem mục OMC HUD bên dưới)

claude-sessions/      Widget macOS hiện các session Claude Code đang chạy (mục `widget` của install.sh, xem mục
                      Widget Claude sessions bên dưới)

tests/                Test của install.sh (`node --test 'tests/*.test.mjs'`, chạy từ thư mục gốc repo)

README.en.md          Phần cài đặt bằng tiếng Anh; phải khớp mục "Cài đặt" của file này
```

Chuỗi thiết kế: `brainstorm-pro` → `ck-plan` → `cook` chạy liền mạch, không dừng hỏi ở giữa (trừ
các gate tương tác trong phase design của brainstorm-pro/cook; từ cook Step 2 trở đi chỉ dừng cho hai câu hỏi trên trang interview: câu NEEDS_CONTEXT khó đổi lại ở Step 3 và câu hỏi push ở Step 6).

## Ràng buộc cần biết

- **3 skill phải nằm cạnh nhau trong cùng một thư mục.** `cook/SKILL.md` đọc
  `../ck-plan/references/plan-writing.md`, `../ck-plan/references/plan-organization.md` và `../ck-plan/references/output-standards.md` bằng
  đường dẫn tương đối để lấy format plan. Tách ra là hỏng.
- **Mục `## Live check`.** Repo nào muốn cook chạy thử và xem ảnh khi diff chạm một vùng code thì khai báo trong CLAUDE.md gốc: mỗi `### <khu vực>` có `- paths:` (glob), `- run:` (lệnh, có thể lặp), `- look at:` (glob ảnh). Không có mục này thì Step 5 chạy như cũ và ghi "Runtime check: skipped". Lệnh khai báo không được hiện cửa sổ hay kích hoạt app; `verifier` chỉ chạy đúng các lệnh `run`.
- **Vòng review của cook (Step 5).** Hai dispatch có điều kiện cùng gửi trong một message với reviewer: `security-reviewer` (Dispatch 4, mỗi repo khớp một agent, mọi cỡ diff) khi dòng thêm khớp danh sách mẫu nhạy cảm (secret, auth, crypto, exec, SQL thô, HTML không escape, đường dẫn/request input, deserialize...) hoặc file manifest dependency đổi; và một `code-reviewer` chỉ tìm bug (Dispatch 5) khi diff > 400 dòng. Critical/High của cả hai cũng chặn và phải qua Finding check. Re-review: Dispatch 4 chạy lại có phạm vi, tối đa một lần mỗi vòng, cho repo mà batch sửa có lỗi do nó báo; Dispatch 5 không chạy lại. Lỗi chặn (Section A ❌, Critical/High, Runtime ❌/BROKEN) phải qua Finding check: một `verifier` trả CONFIRMED / REFUTED / UNCLEAR cho từng lỗi, chỉ lỗi CONFIRMED mới vào batch sửa (REFUTED và UNCLEAR ghi vào mục Claude tự quyết của báo cáo cuối). Lỗi có sẵn ở base trong code diff không đụng tới (Pre-existing) và chỗ plan bỏ sót (Plan gaps) không chặn, được đưa vào mục Để bạn quyết của báo cáo cuối. Luật thrash: re-review đánh dấu một lỗi NOT RESOLVED, hoặc hai re-review liên tiếp đều trả lỗi chặn CONFIRMED trong cùng một hàm thì batch sửa kế tiếp giao cho `debugger` (tìm root cause, viết test tái hiện trước), thay vì `executor`. Tối đa 3 vòng sửa chặn, không bao giờ mở batch thứ tư; hết 3 vòng mà còn lỗi thì cook dừng lặp và báo thẳng phần còn lại.
- **`agents/` là dependency thật, không phải tuỳ chọn.** `cook` dispatch theo tên:
  `executor`, `code-reviewer`, `test-engineer`, `code-simplifier`, `writer`,
  `designer`, `debugger`, `explore`, `document-specialist`, `verifier` (Runtime check, Finding check), `security-reviewer` (khi diff khớp mẫu nhạy cảm). Thiếu thì cook vẫn chạy
  nhưng phải fallback sang agent mặc định và chất lượng giảm.
- **Không có CLI `ck`.** Tên `ck-plan` chỉ là di sản đặt tên; mọi thứ chạy trong skill.
- **`routing-bug-fixes-to-cook` cần 1 dòng trong `~/.claude/CLAUDE.md`** để được gọi đúng lúc (thêm
  thủ công):
  ```
  - Bug fix: once the root cause is confirmed, invoke the `routing-bug-fixes-to-cook` skill before writing the fix.
  ```
  Skill này dùng chế độ Step 1 rút gọn của `cook`, nên phải cài cùng bản `cook` trong repo.
- **`cook` nên cài cùng `subagent`.** Quy tắc model của subagent và hook `PARTIAL` nằm ở mục `subagent`;
  thiếu thì cook vẫn chạy nhưng không có hai thứ đó.
- `install.sh` merge các `settings/<mục>.json` đã chọn vào `~/.claude/settings.json` (`env` theo từng biến, các
  key khác bị ghi đè, nhóm hook được thêm vào), ghi các khối trong `claude-md/`, cài `mods/` và đặt
  `CLAUDE_CODE_PLUGIN_DIRS` (mục `compact`), nhưng không đụng tới plugin từ marketplace (`enabledPlugins`). Riêng
  `hud/install.sh` ghi 2 key `statusLine`, `omcHud`.

## cmux

cmux không tự sync settings giữa các máy, nên repo giữ bản copy của 2 file:

| File trong repo | Vị trí trên máy |
|---|---|
| `cmux/cmux.json` | `~/.config/cmux/cmux.json` — settings, shortcuts |
| `cmux/config.ghostty` | `~/Library/Application Support/com.cmuxterm.app/config.ghostty` — config Ghostty mà cửa sổ Settings của cmux ghi (font, cursor…) |

Cài trên máy mới (file đang có được giữ lại dạng `<file>.<timestamp>.bak`):

```bash
bash ~/.claude/skills-repo/install.sh --only cmux
```

`bash ~/.claude/skills-repo/cmux/install.sh` vẫn chạy riêng được.

Đẩy thay đổi ngược lên repo:

```bash
cd ~/.claude/skills-repo
cp ~/.config/cmux/cmux.json "$HOME/Library/Application Support/com.cmuxterm.app/config.ghostty" cmux/
git add cmux && git commit -m "..." && git push
```

Setting chỉnh trong cửa sổ Settings mà **không có trong `cmux.json`** thì nằm trong plist của macOS
(`com.cmuxterm.app`), không đi theo repo. Muốn sync thì ghi nó vào `cmux.json`:
`cmux config set <setting.path> <value>` (`cmux config get <path>` cho biết giá trị đang lấy từ đâu).
Giá trị trong `cmux.json` đè lên giá trị trong cửa sổ Settings.

`cmux config doctor` báo lỗi ở các shortcut dạng object (`{"first": {...}}`). Dạng này do cửa sổ
Settings tự ghi và app vẫn đọc được, chỉ schema của doctor là không chấp nhận.

## OMC HUD

Statusline của plugin oh-my-claudecode (OMC). Repo mang theo runtime HUD đã tách khỏi plugin, nên máy mới
không cần cài plugin OMC (Claude Code phải đã đăng nhập để lấy rate limit). Repo giữ:

| File trong repo | Vị trí trên máy |
|---|---|
| `hud/omc-hud.mjs` | `~/.claude/hud/omc-hud.mjs` — wrapper gọi HUD (bản vendored trước, plugin cache sau), ẩn các bucket `sn:`/`fable:`/`extra:` |
| `hud/omc/` | `~/.claude/hud/omc/` — runtime HUD của OMC, phiên bản ghi trong `hud/omc/package.json`, tạo bằng `hud/vendor.sh`, không sửa tay |
| `hud/vendor.sh` | tạo lại `hud/omc/` từ plugin cache (bản mới nhất đã build, hoặc bản truyền vào) |
| `hud/PATCH-NOTES.md` | `~/.claude/hud/PATCH-NOTES.md` — các patch chỉ còn cần khi HUD rơi về plugin cache |
| `hud/settings.json` | key `statusLine` và `omcHud` của `~/.claude/settings.json` (layout, element bật/tắt) |

Cài trên máy mới (file đang có được giữ lại dạng `<file>.<timestamp>.bak`, thư mục `omc` cũ thành
`omc.<timestamp>.bak`; `settings.json` chỉ bị thay 2 key trên, các key khác giữ nguyên):

```bash
bash ~/.claude/skills-repo/install.sh --only hud
```

`bash ~/.claude/skills-repo/hud/install.sh` vẫn chạy riêng được.

Lên bản OMC mới: cập nhật plugin trên một máy có nó, rồi

```bash
cd ~/.claude/skills-repo
bash hud/vendor.sh        # tạo lại hud/omc từ bản plugin mới nhất
# kiểm tra output giống hệt plugin cache (diff phải rỗng):
IN='{"cwd":"'$PWD'","model":{"id":"claude-opus-5-5","display_name":"Opus 5.5"},"transcript_path":"/nonexistent"}'
V=$(node -p "require('./hud/omc/package.json').version")
diff <(echo "$IN" | node -e "import('$HOME/.claude/plugins/cache/omc/oh-my-claudecode/$V/dist/hud/index.js')" 2>&1) \
     <(echo "$IN" | node -e "import('$PWD/hud/omc/dist/hud/index.js')" 2>&1)
bash hud/install.sh
git add hud/omc && git commit -m "Vendor OMC HUD <version>"
```

Nếu hai output chỉ khác nhau ở số phút đếm ngược, chạy lại phần kiểm tra.

Đẩy thay đổi ngược lên repo:

```bash
cd ~/.claude/skills-repo
cp ~/.claude/hud/omc-hud.mjs ~/.claude/hud/PATCH-NOTES.md hud/
node -e 'const s=require(process.env.HOME+"/.claude/settings.json");console.log(JSON.stringify({statusLine:s.statusLine,omcHud:s.omcHud},null,2))' > hud/settings.json
git add hud && git commit -m "..." && git push
```

## Widget Claude sessions

App macOS nhỏ viết bằng Rust (cargo workspace `claude-sessions/`: `claude-sessions-core` logic thuần, `claude-sessions-macos` lớp AppKit, `claude-sessions` binary, `xtask` build/đóng gói), hiện các session Claude Code đang mở trên máy trong một
widget nổi luôn nằm trên cùng, kể cả trên app toàn màn hình (YouTube fullscreen).

![Widget Claude sessions](claude-sessions/docs/images/07-mixed-hover.png)

Ảnh demo từng tính năng: [claude-sessions/README.md](claude-sessions/README.md).

- Đọc `~/.claude/sessions/*.json` mỗi giây, file mà mỗi session Claude Code tự ghi: `status` là `busy`
  (đang chạy), `waiting` (`waitingFor`: `permission prompt` → chờ duyệt, còn lại → chờ trả lời) hoặc
  `idle` (xong, chờ bạn). Bỏ qua tiến trình đã chết và các lần chạy `claude -p` / SDK (`entrypoint` bắt đầu bằng
  `sdk-`, ví dụ lời gọi phụ của plugin TokenEconomizer trong thư mục tạm `te-side-*`): chỉ session bạn mở mới có thẻ,
  được đếm và vào `Vừa đóng`. Không cần hook hay mod.
  `busy` mà lượt chính đã kết thúc còn agent nền đang chạy (dòng `turn_duration` cuối của transcript có `pendingBackgroundAgentCount`/`pendingWorkflowCount`) thì hiện `chờ N agent nền` (dòng `thư mục` của thẻ thêm ` · N agent` khi N > 0) với màu `đang chạy` (xanh) khi N > 0 (N = 0 thì màu, nhóm và thứ tự như `xong`, trừ khi `statusUpdatedAt` của file session sau `timestamp` của dòng `turn_duration` đó: Claude Code đã ghi lại `busy` sau lượt, ví dụ agent nền đã dừng chờ lệnh Bash nền của chính nó rồi chạy lại mà Claude Code không đếm; khi đó hiện `chờ agent nền` với cùng màu, icon, nhóm và nút như `chờ N agent nền`), tính vào nhóm `đang chạy` và xếp cùng nhóm đó, nhưng vẫn hiện câu trả lời cuối và cho `Nhờ Claude` như dòng `xong`; có dòng user/assistant chính mới thì lại là `đang chạy`. `status` = `shell` (lượt chính xong nhưng còn lệnh Bash chạy nền) hiện `chờ lệnh nền`, cùng màu, nhóm và nút `Trả lời…` như trên nhưng không có số agent.
- Thu gọn: viên kính (vibrancy thật, `NSVisualEffectView`) hình viên thuốc cao 30 pt, rộng theo số session (không bao giờ hiện quota, xem `Quota`), không có chữ "Claude", chỉ có số session theo trạng thái: nhóm chờ (`chờ duyệt` + `chờ trả lời`) là huy hiệu đỏ đặc với số trắng, các nhóm còn lại (`xong`, `đang chạy`) là chấm màu + số xám nhạt hơn; khi có session có tin mới thì nhóm vàng icon sparkle + `N` hiện đầu tiên.
- Rê chuột vào thì mở danh sách kính rộng 560 pt, bo góc 20 pt, hiện ra bằng scale 0.96→1 kèm mờ dần từ góc của viên (0.28 s; đóng 0.16 s; luôn bật). Header cao 38 pt, quota (vòng `5h %` kèm giờ reset hoặc dự báo hết, rồi vòng `Tuần %`) và số session theo nhóm đều nằm ở đầu phải để tai thỏ MacBook không che; khi hẹp thì ghi chú reset rồi tới `Tuần` nhường chỗ trước (có dự báo thì `Tuần` nhường trước). Session xếp thành các nhóm bo góc 13 pt (inset grouped, đường kẻ mảnh giữa các dòng) dưới tiêu đề `Cần bạn`, `Xong`, `Đang chạy` (chữ hoa chữ đầu câu). Nút là viên thuốc (nút chính màu xanh dương), đáp án câu hỏi dạng radio, ô trả lời bo tròn với nút gửi tròn xanh. Mỗi thẻ có: icon trạng thái (cảnh báo = chờ duyệt, dấu hỏi = chờ trả lời, tích = xong, vòng chấm = đang chạy, đồng hồ cát = `chờ N agent nền`, `chờ agent nền` hoặc `chờ lệnh nền`) và tiêu đề, dòng trạng thái và nơi làm việc (`chờ duyệt`, `chờ trả lời`, `xong`, `đang chạy`, `chờ N agent nền`, `chờ agent nền`, `chờ lệnh nền`), vạch màu trạng thái ở mép trái, ` · N agent` ở cuối dòng nơi làm việc khi có subagent, chân thẻ khi phiên dùng Chrome hoặc có cổng, lệnh nền, RAM cao hay CPU cao, và cột phải cố định gồm thời gian (khi rê chuột hoặc chọn bằng bàn phím, nút `Trả lời…`, `Dừng` hoặc `✕` thay chỗ thời gian). Session đang chạy có thêm thanh tiến độ mảnh kèm dòng task. Session vừa chuyển từ đang chạy
  sang xong/chờ thì widget tự mở 5 giây.
- Dấu mới bật khi session chuyển từ đang chạy sang xong/chờ, hoặc khi PR của session có sự kiện. Mỗi session là một dòng trong nhóm bo góc (không còn thẻ riêng cách nhau 4 pt). Dấu ở phần Claude là icon sparkle vàng trước tiêu đề + nền ấm nhạt (ngả vàng rất nhẹ) trên cả thẻ; sự kiện PR chỉ tô tím nhạt đúng mục PR đó, kèm icon sparkle tím; PR có dấu nhưng nằm trong danh sách (nút icon danh sách + N) thì nút đó được tô tím. Dấu vẫn xoá theo cả session. Dấu mất khi bấm dòng / link / mục PR, khi chuột dừng 1 giây trên dòng trong khung mở rộng (sparkle và nền mờ đi; lướt qua không tính), khi `Nhờ Claude`/duyệt/từ chối gõ thành công, khi session chạy lại, hoặc khi pane của nó được focus trong cmux qua 2 lần kiểm tra liền nhau (mỗi 2 giây, chỉ khi cmux ở trước và còn dấu, bằng `cmux identify`). Dấu không còn sau khi mở lại app. Khi cmux đang ở trước và pane được focus của nó chính là pane của session vừa chuyển trạng thái, dấu vẫn bật (rồi xoá như trên) nhưng không kêu và widget không tự mở 5 giây; sự kiện PR giữ nguyên; cmux lỗi, quá thời gian hoặc session ngoài cmux thì xử lý như bình thường.
- Tên dòng lấy theo thứ tự: tên đặt bằng `/rename` → tiêu đề AI → prompt đầu (bỏ `/clear`, lệnh không đối số,
  thẻ hệ thống; cắt 200 ký tự, hiện tối đa 2 dòng) → tên mặc định. Tiêu đề lấy từ prompt đầu thì bỏ lệnh `/…` đứng đầu và viết hoa chữ đầu (nếu chữ đầu tiên là đường dẫn, URL, `--cờ`, mention, tên file hay định danh như `useState` thì giữ nguyên); rê chuột vào thì thấy tin nhắn gốc. Tên bạn đặt giữ nguyên, kể cả sau khi resume session (widget lấy dòng `custom-title` cuối cùng trong cả transcript). Dòng `Vừa đóng` dùng cùng tiêu đề. Mẹo: gõ `/rename` để Claude tự đặt tên.
- Session có task (TaskCreate/TaskUpdate, `~/.claude/tasks/<sessionId>/`) thì hiện thêm dòng nhãn có icon danh sách `đã xong/tổng · việc đang làm` (chữ thường, không có ô tích);
  xong hết thì ẩn. Có task đang làm thì hiện chữ của nó (không có chữ thì chỉ hiện số), không thì hiện task chờ đầu tiên.
- Session đang chạy hiện thêm dòng `Bash: …` là tool Claude vừa gọi gần nhất (chỉ đọc phần transcript mới được ghi từ giây trước, tối đa 256 KB, không đọc cả file, chỉ phân tích dòng có `"tool_use"`); hết chạy thì dòng này biến mất.
- Dòng `chờ duyệt` hiện lệnh hoặc file đang xin duyệt (đọc từ transcript); nhiều tool cùng chờ hoặc tool
  lạ thì hiện "Cần duyệt trong cmux".
- Mỗi màn hình đang cắm có một viên riêng với cùng danh sách. Vị trí lưu theo từng màn hình (UUID màn hình, toạ độ tính từ màn hình đó; rút rồi cắm lại thì viên về đúng chỗ cũ); vị trí cũ của viên duy nhất (`pillX`/`pillY`/`pillWidth`) được chuyển một lần sang màn hình đang chứa viên đó. Rê chuột và ô gõ lý do từ chối chỉ tác động lên viên của màn hình đó; kéo chỉ dừng ở mép màn hình của viên đó. Tự mở 5 giây, tự ẩn 30 giây (bên dưới), âm báo và cửa sổ `Cài đặt` dùng chung cho mọi viên.
- Kéo để đổi vị trí (nhớ vị trí sau khi mở lại; vị trí lưu từ viên cũ rộng 232 pt được dịch một lần để viên neo bên phải vẫn sát mép phải). Kéo sát mép màn hình hay thanh menu thì macOS không bắt vào tính năng chia cửa sổ (tiling); viên nằm đúng chỗ buông (kéo quá mép màn hình thì viên nằm sát mép đó); nếu hướng mở đổi thì khung đang mở dời lại quanh viên. Hướng mở theo vị trí: nửa trên mở xuống, nửa dưới mở lên; phần ba
  trái/phải mở sang phải/trái; phần ba giữa mở đều hai bên. Chuột phải chỉ còn `Cài đặt…`, đường kẻ, `Thoát`, trừ ba mục thêm lên đầu menu: chuột phải một PR đang theo dõi (mục PR trên thẻ, dòng PR trong menu `…`, hoặc nút `Nhắc duyệt` / `Nhờ Claude` của nó) thêm `Ẩn PR #<id> ở session này`, chọn thì PR chỉ bị ẩn khỏi session đó: mục PR biến mất ngay, PR cũng rời menu `…` (dòng PR và dòng link thô), chip link, số đếm và dấu chưa xem của session đó (PR kế tiếp dồn lên), còn session khác có PR đó vẫn hiện; không session nào còn giữ PR thì widget thôi hỏi Bitbucket về nó, không kêu và không bật thẻ vì nó; chuột phải dòng gom PR đã xong (từ 1 PR), hoặc mục của một PR đã merge/đóng khi session có từ 2 PR như vậy, thêm `Ẩn <N> PR đã xong ở session này`, ẩn cùng lúc mọi PR đã merge/đóng mà session có lúc mở menu (kể cả PR còn dấu chưa xem, không gồm PR xong trong lúc menu đang mở), và `Hiện lại` đưa chúng về; chuột phải bất kỳ đâu trên thẻ của session có PR đã ẩn thêm `Hiện lại <N> PR đã ẩn`, đưa tất cả về ngay với trạng thái biết gần nhất (lượt hỏi Bitbucket kế tiếp cập nhật, không kêu); danh sách ẩn chỉ nằm trong bộ nhớ, thoát app thì mọi PR hiện lại, session biến mất thì bỏ danh sách của nó; `Cài đặt…` (hoặc ⌘, khi widget đang nhận bàn phím) mở cửa sổ `Cài đặt` (bên dưới). `Độ đậm nền` (0/25/50/75/92%, mặc định 25%, nhớ sau khi mở lại; chỉ áp cho viên thu gọn: kính và nền của viên theo mức này, 0% thì chỉ còn các con số; khung danh sách luôn là kính) nằm ở nhóm `GIAO DIỆN` của cửa sổ đó.
- Âm báo: session vừa xong (chạy → xong) kêu `Glass`, session vừa chuyển sang chờ bạn (chạy → chờ) kêu `Funk`; mỗi giây tối đa một tiếng, `Funk` ưu tiên, lần quét đầu không kêu; bỏ qua session có pane đang được focus trong cmux (cmux ở trước, kiểm tra bằng `cmux identify` chỉ khi có chuyển trạng thái). Công tắc `Âm thanh thông báo` ở nhóm `GIAO DIỆN` của `Cài đặt`, lựa chọn được nhớ sau khi mở lại app và có tác dụng ngay.
- Dòng PR (cần mục Keychain `bitbucket-api-token`, tạo bằng `security add-generic-password -s bitbucket-api-token -a <email> -w`; không có mục này thì không có tính năng PR và widget chạy như cũ). PR của session gồm: link `https://bitbucket.org/<workspace>/<repo>/pull-requests/<n>` xuất hiện trong prompt hoặc câu trả lời của Claude (không tính output của tool, không tính output của lệnh `!` bash-mode và lệnh local `<bash-stdout>`, `<bash-stderr>`, `<local-command-stdout>`, `<local-command-stderr>`, không tính subagent), cộng các PR đang mở của bạn trên repo và nhánh ghi ở dòng thư mục của thẻ (giữ lại cả khi đổi repo hoặc nhánh). Tối đa 20 PR đang mở mỗi session (PR đang mở thứ 21 trở đi nằm trong mục PR của danh sách mở rộng; PR đã merge/đóng không tính vào giới hạn này). Thứ tự: PR đang mở trước, PR đã merge/đóng sau, mỗi nhóm gồm PR từ link theo thứ tự xuất hiện, rồi PR theo nhánh. Chip `PR #N` chỉ bị bỏ khi PR đó có trong danh sách PR (kể cả đang nằm trong dòng gom); link `/pull-requests/12` và `/pull-requests/12/diff` chỉ cho một PR. Link tới PR trong workspace bạn không đọc được (403/404, ví dụ link mẫu) chỉ được thử một lần rồi bỏ qua, không làm hỏng việc theo dõi các PR khác.
- Các PR của session nằm trong một danh sách bo góc 10 pt (nền hơi tối, đường kẻ mảnh giữa các mục). Mỗi PR là một mục cao cố định 42 pt dù hiện nút nào. PR đã merge/đóng mà không còn dấu chưa xem được gom vào một dòng cao 28 pt nằm dưới các mục còn lại, ghi `N đã merge · M đã đóng` (loại nào bằng 0 thì bỏ), gom từ 1 PR; bấm dòng đó để mở (các PR đã gom hiện ngay bên dưới) hoặc thu lại, và widget thu lại thì dòng gom cũng thu. PR đã merge/đóng có sự kiện mới vẫn giữ mục riêng cho đến khi bạn xem. Bên trái là ô vuông nhỏ có icon PR tô theo trạng thái (mở: nhánh xanh lá; đã merge: merge chàm; đã đóng: ✕ đỏ). Dòng 1: `#n` rồi tiêu đề (cắt bằng `…`; PR đã merge/đóng thì tiêu đề mờ hơn; chưa có tiêu đề thì chỉ `#n`). Dòng 2 gồm các phần: `k yêu cầu sửa` (đỏ, icon ✗), `đã duyệt/reviewer` (xanh lá khi có người duyệt, icon tích), số bình luận (icon bình luận), `CodeRabbit <nhãn>` (icon con thỏ), `<tên> · <thời gian bình luận cuối của người khác>`, `cũ <thời gian>`; phần nào không áp dụng thì ẩn, hết chỗ thì bỏ `cũ`, rồi tên người, rồi chữ `CodeRabbit ` (còn icon con thỏ và nhãn). PR đã merge/đóng: dòng 2 chỉ là chữ `đã merge` / `đã đóng` màu xám (ô icon vẫn tô theo trạng thái), không có nút. PR đang mở không có gì cho dòng 2 thì dòng 1 nằm giữa mục. Nút nằm bên phải mục, căn giữa theo chiều dọc, cao 22 pt: `Nhắc duyệt` (nút chính, nền xanh dương) rồi `Nhờ Claude`; không còn hàng riêng cho nút và không còn nhãn CodeRabbit đứng một mình. Nhãn CodeRabbit chỉ hiện trên PR đang mở, một trong `đang review`, `N góp ý`, `còn X/N`, `chờ duyệt`, `đang nhắc`, `duyệt lỗi`, `xong`, `đã duyệt`, `bỏ qua`, `lỗi`. `đã duyệt` lấy từ việc tài khoản CodeRabbit (tài khoản đăng các bình luận có marker) đã duyệt PR, không lấy từ build status. Tài khoản CodeRabbit đã duyệt thì luôn hiện `đã duyệt`, kể cả khi build status của CodeRabbit vẫn đang chạy. `còn X/N` thay `N góp ý` khi CodeRabbit đã review xong và còn X trên N thread góp ý inline chưa được trả lời (thread = một bình luận inline cấp cao của CodeRabbit cùng mọi bình luận con; được trả lời khi có người khác trả lời và bình luận mới nhất là của CodeRabbit, hoặc khi CodeRabbit đã sửa bình luận gốc thành `✅ Addressed in commit …`, bất kể ai viết sau; Resolve của Bitbucket không được đọc). Khi CodeRabbit đã xong (`xong`, `chờ duyệt`, `đang nhắc`, `đã duyệt`), đã biết số thread, không còn thread nào chưa trả lời và không còn bình luận nào của người review (không phải tác giả PR, không phải bạn, không phải tài khoản CodeRabbit, không gọi `@coderabbit`) mà bạn chưa trả lời trong thread của nó thì nút `Nhờ Claude` ẩn, trừ khi một build status không phải của CodeRabbit trên commit mới nhất của PR đang FAILED (pipeline lỗi): khi đó nút vẫn hiện, và pipeline còn đang chạy hoặc đang lỗi được đọc lại mỗi 300 giây sau khi CodeRabbit đã xong; các trường hợp còn lại (không có CodeRabbit, đang review, lỗi, bỏ qua, chưa biết số thread) vẫn hiện như cũ. `chờ duyệt` là khi mọi góp ý inline của CodeRabbit đã được trả lời và CodeRabbit đáp sau câu trả lời đó (PR không có góp ý nào cũng tính), mà CodeRabbit chưa duyệt; PR có nhãn `bỏ qua` (CodeRabbit bỏ qua lượt review của commit sau, ví dụ `Review skipped`, `Review paused`, `No files to review`) mà CodeRabbit đã có ít nhất một góp ý inline và thread nào cũng đã có người khác trả lời (hoặc đã thành `✅ Addressed in commit …`) cũng tính là `chờ duyệt` (hoặc `đang nhắc`), dù CodeRabbit không đáp lại câu trả lời; PR bị bỏ qua từ đầu (chưa có góp ý inline) hoặc còn thread chưa ai trả lời thì vẫn `bỏ qua`; `đang nhắc` là khi có bình luận `@coderabbitai approve` (hoặc `@coderabbit approve`, của bất kỳ ai) mới hơn bình luận cấp cao nhất mới nhất của CodeRabbit; trạng thái này không phải trạng thái cuối, không kêu, và kết thúc khi CodeRabbit đăng bình luận cấp cao nhất kế tiếp (trả lời inline không làm nó kết thúc), hoặc status CodeRabbit được cập nhật sau lệnh, hoặc sau 600 giây kể từ lệnh (tính từ lúc widget đăng lệnh bằng nút `Nhắc duyệt` nếu muộn hơn; lệnh widget chỉ mới thấy khi đọc bình luận thì tính từ giờ của lệnh); hết `đang nhắc` thì quay về `chờ duyệt` hoặc `duyệt lỗi`. `duyệt lỗi` (đỏ, rê chuột thấy lý do) là khi lệnh duyệt mới nhất thất bại: status CodeRabbit là `Approve command performed … Approval skipped: <lý do>` (trừ `already approved`, tính là đã duyệt), hoặc CodeRabbit đăng bình luận cấp cao chứa `approval failed` sau lệnh (lý do là dòng chứa `approval failed` trong bình luận đó). Nó hết khi có commit mới, lượt review mới (status không phải `Approve command performed`) hoặc lệnh approve mới hơn; kêu `Funk` một lần cho mỗi lượt review, không có nút `Nhắc duyệt`, còn `Nhờ Claude` ẩn/hiện như `chờ duyệt`. `đang review` kết thúc ngay khi CodeRabbit đăng bình luận tóm tắt (summary) sau lúc bắt đầu review, không chờ build status của CodeRabbit (status này thường trễ vài phút). Nút `Nhắc duyệt` chỉ hiện ở `chờ duyệt` (trước nút `Nhờ Claude`): bấm là đăng bình luận `@coderabbitai approve` lên PR bằng tên bạn, không hỏi xác nhận, rồi dòng chuyển sang `đang nhắc` và lượt hỏi Bitbucket kế tiếp chạy ngay; lỗi (ví dụ 403 do token thiếu quyền ghi) thì kêu beep, nút hiện `Lỗi — bấm thử lại` và dòng giữ nguyên, bấm lần hai khi lần đầu còn đang gửi thì bị bỏ qua. `chờ duyệt` kêu `Glass` một lần. `/comments` được đọc tối đa 20 trang × 100 bình luận. Bình luận của CodeRabbit (có marker `coderabbit.ai/#html-comment`) không tính vào phần bình luận cuối của người khác. Bấm chỗ nào của mục PR (trừ các nút) cũng mở PR trên trình duyệt; rê chuột thấy tiêu đề đầy đủ (chưa có tiêu đề thì `PR #n`). PR đã đóng khi mới thấy thì ẩn hẳn; PR đóng khi đang theo dõi được giữ đến hết session và không hỏi lại; khi dấu chưa xem của nó mất thì nó nằm trong dòng gom.
- PR có sự kiện mới (bình luận mới, thêm duyệt, thêm yêu cầu sửa, merge, đóng) thì widget tự mở 5 giây và kêu: bình luận, yêu cầu sửa, đóng kêu `Funk`; duyệt, merge kêu `Glass` (`Funk` ưu tiên). CodeRabbit review xong cũng là một sự kiện, kêu một lần cho mỗi lượt review: có góp ý hoặc lỗi kêu `Funk`, sạch hoặc đã duyệt kêu `Glass`; bình luận của CodeRabbit không kêu; review đã xong sẵn lúc widget mới thấy PR thì không kêu. Hỏi Bitbucket mỗi 45 giây (và ngay khi session có PR mới hoặc đổi repo, đổi nhánh); trạng thái CodeRabbit còn thiếu của commit mới (10 phút đầu) được hỏi mỗi lượt, sau đó tối đa 5 phút một lần (`đang review` vẫn hỏi mỗi lượt). Khi PR còn mở và còn thread CodeRabbit chưa xong, bình luận được đọc lại tối đa 5 phút một lần (CodeRabbit sửa bình luận thành `Addressed` mà `comment_count` không đổi; không áp dụng khi status còn `đang review`). `đã duyệt` được thấy mỗi lượt qua tài khoản CodeRabbit trong `participants`; PR còn mở mà CodeRabbit đã review xong (`N góp ý` / `xong`) thì trạng thái vẫn được hỏi lại tối đa 5 phút một lần, để thấy lỗi về sau; pipeline (build status không phải của CodeRabbit) trên commit mới nhất còn đang chạy hoặc đang lỗi thì status được hỏi lại tối đa 5 phút một lần, cả khi CodeRabbit đã xong. Quá 300 giây không lấy được danh sách PR đang mở của workspace nào (ví dụ mất VPN) thì mỗi dòng thêm `cũ <thời gian>` tính từ lần thành công cuối.
- Nút `Nhờ Claude` ở bên phải mỗi mục PR đang mở gõ prompt vào pane cmux của session, khi session đang `xong`, `chờ N agent nền`, `chờ agent nền` hoặc `chờ lệnh nền` và chạy trong cmux; nếu không thì nút bị làm mờ (không bấm được) với gợi ý `Chỉ gửi được khi Claude đã xong lượt`, và beep chỉ còn khi trạng thái đổi giữa lúc vẽ và lúc bấm, không gõ gì. Prompt mặc định: `Đọc các bình luận chưa xử lý và kết quả pipeline của PR {url}, sửa code theo đó, push, rồi trả lời từng bình luận.` (`{url}` = link PR, `{id}` = số PR; xuống dòng đổi thành dấu cách). Ô nhập đang gõ dở được xoá trước như `Từ chối…` (Ctrl-Y trong Claude khôi phục). PR đã đóng không có nút.
- Phản hồi khi bấm: mọi nút gửi (`Nhờ Claude`, `Nhắc duyệt`, `Cho phép`, `Từ chối`, `Trả lời…`, `Dừng`, `Mở lại`) tự hiện trạng thái ngay trên nút: `Đang gửi…` (nút bị khoá), rồi `Đã gửi ✓` hoặc `Lỗi — bấm thử lại` trong 3 giây rồi về như cũ; nút icon dùng vòng quay, dấu tích, nền đỏ; `Mở lại` hiện `Đang mở…` / `Lỗi — đã copy lệnh` ở cuối dòng. Khối duyệt hoặc `Nhắc duyệt` đã biến mất thì một dòng `Đã gửi ✓` thế chỗ 3 giây. Đang gửi dở thì mọi lần gửi khác tới cùng session đều bị bỏ qua (beep); gửi quá 15 giây tính là lỗi.
- Cửa sổ `Cài đặt` (chuột phải → `Cài đặt…`, hoặc ⌘, khi widget đang nhận bàn phím): một trang cuộn bằng kính, kiểu Cài đặt iOS, gom mọi tuỳ chỉnh thành sáu nhóm. `GIAO DIỆN`: `Độ đậm nền` (các mức như trên) và công tắc `Âm thanh thông báo`. `PHÍM TẮT`: `Mở widget` và `Nhảy tới session chờ` (bấm để chọn tổ hợp khác hoặc `Tắt`; tổ hợp bị app khác chiếm thì hiện đỏ kèm chú thích). `CLAUDE`: công tắc tự cho phép lệnh Bash khi bypass (mục `Tự cho phép lệnh Bash khi bypass`). `CHROME`: công tắc tự nhấn `Allow` cho Claude (mục `Tự nhấn Allow cho Chrome`). `PROMPT NHỜ CLAUDE`: ô nhiều dòng, chú thích `{url}` / `{id}`, link `Khôi phục mặc định`; prompt được lưu khi rời ô hoặc khi đóng cửa sổ, để trống thì dùng mặc định. `KẾT NỐI`: Jira (Email, Site, Token) và Bitbucket (Email, Token) với nút `Tạo token…`, `Kiểm tra`, `Lưu` (bên dưới). Độ đậm nền, âm thanh và phím tắt có tác dụng ngay. Đóng bằng `Esc` (không khi đang gõ), ⌘W hoặc chấm đỏ; mở lần hai thì đưa cửa sổ đang mở lên trước. Khi cửa sổ đóng, bàn phím trả về app đang ở trước lúc mở (ví dụ cmux); trong ô Token macOS có thể hiện gợi ý `Passwords…`, lần `Esc` đầu chỉ đóng gợi ý đó. Khi cửa sổ mở, widget vẫn cập nhật phía sau; phím tắt toàn hệ thống (`⌃⌥Space`, `⌃⌥→`) không làm gì (beep). Phím tắt cũng không làm gì khi menu chuột phải đang mở, và thẻ mở bằng rê chuột giữ mở trong lúc menu chuột phải mở.
- Process do Claude start: widget quét env của mọi process mỗi 5 giây (`CLAUDE_CODE_SESSION_ID`, syscall `KERN_PROCARGS2`, không fork `ps`) để hiện dev server, lệnh nền và MCP còn chạy: thẻ session sống hiện `:5173 ›` hoặc `N lệnh nền ›` ở bên phải chân thẻ (gập mặc định; `2,6 GB` cam khi tổng RAM ≥ 2 GB, `CPU cao` đỏ khi > 50% CPU suốt 60 giây; các phần cách nhau bằng khoảng trắng; bấm thì danh sách tiến trình mở dưới chân thẻ); dòng `Vừa đóng` còn process hiện `N đang chạy · 886 MB ›` và giữ đến khi hết process (không hết hạn sau 24 giờ, không bị cắt khi quá 5 dòng; dòng có chấm cam), session widget chưa từng thấy mà còn process có dòng `chạy từ …` (bấm để resume trong thư mục của nó), viên có chấm xám kèm số, tiêu đề `Vừa đóng` khi gập hiện chữ cam `· N đang chạy`. Tắt bằng `✕` → `Tắt` (`✕` → `Tắt` đỏ trong 3 giây → `Đang tắt…`; `✕` ở dòng con tắt cả nhóm process, gồm lệnh Bash, vòng lặp shell và process phụ cùng nhóm; `Tắt N` ở dòng session đã đóng tắt mọi process của session đó; `Tắt cả N` ở tiêu đề `Vừa đóng`, hiện khi có từ 2 dòng còn process, tắt mọi process còn sót; bị từ chối thì hiện `Không tắt được`): `SIGTERM`, 3 giây sau `SIGKILL` các process còn sống, chỉ đúng cặp (pid, start) đang hiện. Không hiện thành dòng có nút tắt: MCP và `Claude và MCP` của session đang sống, process của claude còn sống (`claude -p`; riêng `claude` của session ngoài cmux tắt được bằng `✕` trên thẻ), lệnh dưới 5 giây, chính widget và con của nó, process ngoài Claude. Giới hạn: process chạy riêng từ binary hệ thống (`sleep 600 &`, `caffeinate &`) không thấy được vì macOS giấu env của binary hệ thống; process binary hệ thống cùng nhóm với process có thẻ (vòng lặp shell quanh `node`) vẫn hiện và bị tắt cùng. Chi tiết và ảnh: [claude-sessions/README.md](claude-sessions/README.md).
- Bấm một dòng → cmux lên trước, đúng pane của session đó. Session không chạy trong cmux thì chỉ kêu beep (tắt nó bằng `✕` trên thẻ, xem `Tắt session ngoài cmux` bên dưới).
- Lần đầu macOS hỏi quyền "ClaudeSessions điều khiển cmux" (có thể hỏi lại sau mỗi lần build). Quyền Automation
  cho cmux này cần cho cả nhảy pane và duyệt. Lỡ từ chối thì bật lại ở System Settings → Privacy &
  Security → Automation.
- Kéo được từ mọi chỗ trên widget; dời từ 4 pt trở xuống vẫn tính là bấm.
- Session xong/chờ hiện thêm câu trả lời cuối của Claude (tối đa 4 dòng, cắt 600 ký tự, có chữ đậm và code, link hiện thành nhãn ngắn), đọc từ transcript
  `~/.claude/projects/…/<sessionId>.jsonl`.
- Ticket và link: nút (chip) dưới dòng của session lấy từ cả session (prompt bạn gõ, và câu trả lời của Claude trong lượt bắt đầu bằng prompt bạn gõ, kể cả bản tóm tắt `/compact`; không tính output của tool, không tính báo cáo của agent chạy nền `<task-notification>` và câu trả lời của Claude trong lượt bắt đầu bằng báo cáo đó, trừ khi agent hoặc tác vụ nền đó được chạy trong lượt bạn bắt đầu (hoặc lượt kế thừa từ đó): khi ấy câu trả lời của Claude sau báo cáo vẫn được tính, còn nội dung báo cáo thì không): link Jira `/browse/KEY-N` hoặc `selectedIssue=KEY-N` (widget nhớ prefix và host vào `jiraProjects` trong `UserDefaults`), và mã ticket trần như `T6IR-123` khi prefix (2–10 ký tự) đã học được. Thứ tự: ticket bạn nhắc (lần nhắc đầu trước), ticket chỉ Claude nhắc (lần nhắc gần nhất trước), rồi link PR chưa có dòng PR (chip `PR #N`; link PR không phụ thuộc lượt). Link khác không có nút. Các nút nằm trên một hàng vừa chiều rộng, sau đó là nút icon danh sách + `N` (không vừa nổi một nút thì chỉ hiện nút này). `N` là số mục trong danh sách, không tính nút `Kết nối Jira…`. Bấm nút danh sách + `N` bung danh sách ngay trong thẻ (không còn menu); khi danh sách mở, các chip ticket ẩn đi và nút đổi thành `Ẩn danh sách · N`, bấm nút đó để gấp, gấp rồi thì chip hiện lại như trước; danh sách cũng tự gấp khi widget thu lại. Danh sách chia nhóm `Bạn nhắc`, `Claude nhắc`, `PR` (nhóm rỗng thì ẩn), mỗi nhóm có tiêu đề kèm số mục và các mục nằm trong khung bo góc như danh sách PR. Mỗi mục cao cố định 38 pt, hai dòng, có icon vuông nhỏ bên trái: icon loại ticket từ Jira (ticket), icon trạng thái PR (PR: mở xanh lá, đã merge chàm, đã đóng đỏ) hoặc icon link (link khác). Dòng 1 là tiêu đề (cắt bằng "…"; ticket chưa có tiêu đề thì hiện mã). Dòng 2 là mã hoặc `#id`, chấm màu và trạng thái chữ xám; trạng thái Jira viết hoa toàn bộ hiện dạng câu (`CONFIRMING` thành `Confirming`), trạng thái lẫn hoa thường giữ nguyên (`QA Verified`). Bấm bất kỳ đâu trên mục để mở trình duyệt, không nhảy sang cmux; rê chuột lên mục để xem chữ đầy đủ. Khi Jira đã trả tiêu đề, chip ticket hiện icon loại ticket + mã và được tô nền theo nhóm trạng thái (xám, xanh dương, xanh lá như trên); trước đó là chip xám có icon mũi tên + mã. Nhóm `PR` chỉ liệt kê PR mà danh sách PR phía trên không có (PR trong dòng gom tính là có; từ PR đang mở thứ 21 trở đi, và link PR không theo dõi được); `N` đếm danh sách này. Session chỉ có các PR đã nằm trong danh sách ở trên thì không có nút `☰ N`. Rê chuột lên nút ticket hoặc dòng PR để xem tiêu đề đầy đủ. Nút của mỗi session hiện ngay khi transcript của session đó quét xong. Nút vẫn còn khi session đang chạy. Bấm nút mở trình duyệt mặc định, không nhảy sang cmux.
- Tiêu đề ticket Jira (cần mục Keychain `jira-api-token`, tài khoản = email Atlassian, tạo bằng `security add-generic-password -s jira-api-token -a <email> -w`, dùng token classic ở https://id.atlassian.com/manage-profile/security/api-tokens; không có mục này thì danh sách chỉ hiện mã ticket). Widget hỏi `POST https://<host>/rest/api/3/issue/bulkfetch` (lấy `summary`, `status` và `issuetype`; host học từ link Jira đã thấy; chỉ host `*.atlassian.net` được gửi token, site khác thì danh sách chỉ hiện mã ticket; icon loại ticket (URL `iconUrl` của `issuetype`) cũng chỉ tải qua https từ `*.atlassian.net`, mỗi icon một lần mỗi lần chạy, tải lỗi thì thử lại sau 60 giây, và bỏ qua khi token đang bị từ chối): ticket mới tối đa một lượt mỗi 5 giây, làm mới mọi ticket đang hiện mỗi 900 giây, ticket lỗi chờ 60 giây, ticket vắng mặt khỏi mọi session quá 30 giây thì bị bỏ. Khi danh sách có ticket mà Jira chưa kết nối được, cuối danh sách có nút `Kết nối Jira…` (mở `Cài đặt` với con trỏ ở ô Email của Jira).
- Nhóm `KẾT NỐI` của `Cài đặt`: mỗi dịch vụ có dòng trạng thái màu (`Bitbucket: ✓ <email>`, `Jira: ✓ <email>`, hoặc `✗ chưa có token`, `<email> (đang kiểm tra)`, `✗ token bị từ chối (401)`, `✗ không kết nối được`), ô Email (điền sẵn từ Keychain), ô Token (ô mật khẩu thật của macOS) và hàng nút `Tạo token…` (mở trang tạo token), `Kiểm tra`, `Lưu`. Jira có thêm ô Site: site tự đoán hiện mờ làm placeholder; gõ site (dán URL thì chỉ lấy host; phải dạng `<tên>.atlassian.net`) thì app dùng site đó, để trống thì đoán lại; chỉ mở rồi đóng cửa sổ không lưu site. `Kiểm tra` thử token đang gõ (ô trống thì thử token đã lưu) và không ghi gì; `Lưu` thử rồi mới ghi Keychain (Bitbucket `/2.0/user`, Jira `/rest/api/3/myself`), rồi dùng ngay không cần mở lại app. Cả hai hiện `Đang kiểm tra…` / `Đang lưu…` trên nút và dòng ✓/✗ dưới dịch vụ (ví dụ `✗ Jira trả về 401: email hoặc token sai`, `✗ Không kết nối được tới <site>`, `✗ Lỗi HTTP <n>`). Lưu xong thì ô token trống với placeholder `Đã lưu · để trống để giữ`. Token đi qua `security -i` bằng stdin, không nằm trong tham số dòng lệnh. Hộp thoại nhập token và hộp thoại prompt cũ đã bỏ.
- Danh sách cuộn được khi cao hơn khung widget; danh sách ngắn giữ nguyên chiều cao.
- Dòng `chờ duyệt` có nút **Cho phép** (xanh lá) và **Từ chối…** (bấm Từ chối… để gõ lý do, để trống = chỉ từ chối).
  Lệnh dài phải bấm **Xem đủ** mới hiện nút; lệnh quá dài, subagent, nhiều việc cùng chờ hoặc tool lạ
  (MCP…) thì chỉ nhảy tới cmux để duyệt.
- Cơ chế: widget gõ phím hộ vào terminal cmux qua AppleScript (`1` = Yes, Esc = từ chối, lý do từ chối = dán chữ sau Esc rồi Enter), chỉ cho session chạy trong cmux (session ngoài cmux: bấm Cho phép/Từ chối kêu beep và nút hiện `Lỗi — bấm thử lại`), và kiểm lại trạng thái ngay trước khi gõ (đổi rồi thì
  chỉ kêu beep, không gõ gì).
- Quota: header khung mở rộng hiện quota ở đầu phải, ngay trước số session (cả hai ở bên phải để tai thỏ MacBook không che), dưới dạng hai vòng có nhãn `5h` và `Tuần` (mỗi vòng có `N%`); vòng `5h` kèm giờ reset của cửa sổ 5 giờ (`reset HH:mm`, giờ địa phương) rồi mới tới vòng `Tuần`; khi hẹp thì ghi chú reset rồi vòng `Tuần` nhường chỗ (có dự báo thì `Tuần` nhường trước); quota đọc từ `~/.claude/plugins/oh-my-claudecode/.usage-cache-anthropic.json` do OMC HUD ghi (chỉ đọc lại khi file đổi, tối đa 10 giây một lần; `error: true`, thiếu `data` hoặc không có file thì ẩn). Mỗi phần trăm vàng từ 80, đỏ từ 95. Có `hết ~HH:mm` (icon cảnh báo, màu đỏ, thay cho giờ reset) khi tốc độ tăng trong 30 phút gần nhất của cùng cửa sổ 5 giờ (cần ít nhất 2 mẫu cách nhau từ 5 phút) chạm 100% trước lúc reset. Viên thu gọn không bao giờ hiện quota ở mọi mức, chỉ header khung mở rộng có; độ rộng viên chỉ phụ thuộc số session. Không đọc khi đặt `CLAUDE_SESSIONS_ROOT`.
- Dòng thư mục (dưới tiêu đề) ghi trạng thái rồi nơi phiên đang làm: `<repo> · <nhánh>`, nhãn `wt` hoặc `(wt:<tên>)`, rồi ` · N agent`. Checkout chính không có `wt` hay `(wt:…)`; HEAD tách rời thì `<repo> (wt:<worktree>)`; không thuộc repo nào thì ghi tên thư mục. Dòng luôn đúng một dòng. Worktree trùng tên nhánh (bằng tên nhánh, bằng phần sau dấu `/` cuối, hoặc bằng tên nhánh thay `/` thành `-`) chỉ hiện nhãn nhỏ `wt`; khác tên thì ghi `(wt:<tên>)`. Thiếu chỗ thì cắt phần `repo · nhánh` trước bằng `…`, còn trạng thái, nhãn `wt` và `N agent` giữ đủ (chữ trạng thái quá dài, không còn chỗ, thì bỏ nhãn `wt` trước, rồi tới `N agent`). Rê chuột vào thì thấy đủ `repo · nhánh (wt:tên)`. Nơi làm việc lấy từ trường `cwd` trong transcript (32 thư mục khác nhau gần nhất), repo, nhánh và worktree đọc thẳng từ thư mục git, không gọi lệnh `git`. Phiên đã vào một worktree rồi về checkout chính của **cùng repo** thì thẻ vẫn giữ worktree gần nhất, tới khi worktree đó bị xoá hoặc phiên sang repo hay worktree khác, nên thẻ có thể ghi khác HUD (HUD ghi `master`). Phiên chưa từng chuyển thư mục vào worktree thì ghi nhánh của checkout chính. Trước khi đọc xong transcript lần đầu, thẻ ghi theo thư mục lúc mở phiên. Dòng `Vừa đóng` ghi `repo · nhánh`, không ghi worktree; mở lại phiên vẫn vào thư mục lúc mở.
- Số agent: dòng `thư mục` (dưới tiêu đề) có ` · N agent` khi N subagent chạy nổi (`Agent` / `Task`) chưa có kết quả trong phần đuôi transcript đã đọc (256 KB, cùng lần đọc với dòng `Bash: …`, không đọc thêm file); rê chuột để xem `description` của từng agent, mỗi dòng một agent. Agent chạy nền (`run_in_background`) trả kết quả ngay nên không tính ở đây mà vẫn hiện qua trạng thái `chờ N agent nền` (icon đồng hồ cát), cũng cộng vào `N` trên dòng `thư mục` (không có mô tả khi rê chuột); agent gọi từ trước 256 KB cuối thì không thấy.
- Phím tắt toàn hệ thống (Carbon `RegisterEventHotKey`, không cần quyền Accessibility): `⌃⌥Space` mở/đóng widget (khung mở nằm trên màn hình đang có chuột, bật chế độ bàn phím; thẻ đóng khi bấm lại phím tắt, bấm `Esc`, hoặc chuột rời khung nếu chuột đã vào nó; bấm sang app khác thì chỉ kết thúc chế độ bàn phím, bấm phím tắt lần nữa (ví dụ sau khi `↩` nhảy sang cmux) thì bật lại chế độ bàn phím; bấm khi widget đang mở do rê chuột thì chuyển sang chế độ bàn phím thay vì đóng (chỉ rê chuột thì không bao giờ lấy phím); không làm gì khi widget đang ẩn vì không có session nào trong 30 giây), `⌃⌥→` nhảy tới pane cmux của session chờ lâu nhất (chờ duyệt/chờ trả lời trước, rồi session xong còn dấu mới; bấm lại trong 5 giây thì sang session kế tiếp, quá 5 giây thì quay về đầu; session ngoài cmux bị bỏ qua, không có thì beep). Nhóm `PHÍM TẮT` của `Cài đặt` (`Mở widget`, `Nhảy tới session chờ`) để chọn tổ hợp khác hoặc `Tắt` (nhớ sau khi mở lại app, có tác dụng ngay); tổ hợp bị app khác chiếm thì hiện đỏ kèm chú thích.
- Job nền (`claude --bg` / `claude attach`): các dòng lấy theo `claude agents --json` (gọi ngoài luồng UI, tối đa 3 giây mỗi lần, khi tập file session đổi (thêm/bớt file, hoặc đổi loại, job đã đỗ, `unwatched`) hoặc mỗi 30 giây, không gọi trong 2 giây sau lần thử trước; lỗi thì giữ danh sách cũ, danh sách quá 60 giây hoặc chưa có thì quay về đọc file session như trước), nên tab đã mở job nền (/resume, `claude attach`) hiện thành dòng của job đó (id riêng của job); job không ai xem (`unwatched`) có transcript vào nhóm `Chạy nền`; CLI không dùng được thì quay về đọc file session. Job không còn tab nào hiện trong nhóm `Chạy nền N` (nằm dưới các nhóm tab, trên `Vừa đóng`, luôn mở, ẩn khi không có job): mỗi dòng có tên, `thư mục · trạng thái` và hai nút `Mở lại` (mở workspace cmux chạy `claude attach <jobId>`) và `Tắt` (`~/.local/bin/claude stop <jobId>`); mỗi nút hiện trạng thái đang gửi / đã gửi / lỗi ngay trên dòng của nó. Chỉ jobId dạng 8 ký tự hex mới được đưa vào lệnh. Nhóm này không tính vào badge của viên hay số của các nhóm tab. Widget vẫn hiện khi chỉ còn job nền (không có tab nào).
- `Vừa đóng (N)`: dòng gập (disclosure) cuối của danh sách mở rộng (ẩn khi N = 0; bấm để mở/đóng, đóng lại khi widget thu gọn) liệt kê tối đa 5 session vừa kết thúc trong 24 giờ qua, mới nhất trước, mỗi dòng có tiêu đề, `thư mục` và `đóng 12p`. Session được coi là đóng khi lần quét trước còn thấy mà lần này không còn và tiến trình của nó đã kết thúc (nếu tiến trình còn chạy lúc file session vừa biến mất thì widget kiểm tra lại trong khoảng 10 giây; `/clear` giữ nguyên pid nên không phải là đóng; lần quét đầu không đóng gì; session sống lại thì rời danh sách). Danh sách được nhớ qua `UserDefaults` (khoá `closedSessions`; không dùng khi chạy với `CLAUDE_SESSIONS_ROOT`). Bấm một dòng mở tab mới trong workspace cmux hiện tại chạy `cd '<thư mục>' && claude --resume <id> --permission-mode bypassPermissions` (`cmux new-surface --command …`), không mở được tab thì mở workspace mới, rồi dòng biến mất; lỗi thì chép lệnh đó vào clipboard và beep.
- `Trả lời…`: nút (chỉ hiện trên dòng đang rê chuột hoặc đang chọn bằng bàn phím) thay chỗ thời gian của thẻ `xong` (hoặc `chờ N agent nền` / `chờ agent nền` / `chờ lệnh nền`), mở ô nhập (con trỏ nằm sẵn trong ô, gõ và `⌘V` được ngay không cần bấm; mọi ô gõ hiện ra khi widget đang giữ bàn phím, ví dụ `R`, đều vậy); Enter gõ nội dung vào pane cmux của session rồi gửi (để trống thì không gửi; Esc huỷ). Chỉ gửi khi session còn `xong` ngay trước lúc gõ. Thẻ ngoài cmux không có nút này (và phím `R` kêu beep); chỗ đó là `✕`.
- `Dừng`: nút thay chỗ thời gian của thẻ `đang chạy`, chỉ hiện trên dòng đang rê chuột hoặc đang chọn bằng bàn phím (tooltip `Dừng (bấm hai lần)`); bấm lần đầu thì nút đổi sang viên thuốc đỏ `Dừng?` thay cho thời gian ở cột phải, bấm lần hai trong 3 giây thì gửi Esc vào pane cmux (Claude hiện "Interrupted"); quá 3 giây thì về lại như cũ. Chỉ gửi khi session còn `đang chạy` (không phải `chờ N agent nền` hay `chờ agent nền`); thẻ ngoài cmux không có nút này.
- Tắt session ngoài cmux (WebStorm, Terminal, iTerm…): WebStorm giữ `claude` chạy sau khi đóng IDE (trình giám sát `air-session`), nên session vẫn còn trong danh sách. Thẻ của nó, ở mọi trạng thái, có nút `✕` thay chỗ thời gian khi rê chuột hoặc chọn bằng bàn phím (tooltip `Tắt session (bấm hai lần)`): `✕` → `Tắt?` (3 giây) → `Đang tắt…`, lỗi thì `Không tắt được` (bấm để thử lại). Chỉ tiến trình `claude` bị tắt (`SIGTERM`, 3 giây sau `SIGKILL`, đúng cặp pid và giờ start); lệnh nền còn sống hiện ở `Vừa đóng`, mở lại từ đó thì chạy trong cmux. "Ngoài cmux" nghĩa là môi trường của `claude` đọc được và không có `CMUX_SURFACE_ID`; job nền (`kind: bg`), và thẻ mà pid giờ thuộc một tiến trình mới hơn session (pid bị dùng lại) hoặc file session thiếu `startedAt`, không có nút này.
- Chế độ bàn phím (sau khi mở bằng phím tắt; panel thành key window, `didResignKey` luôn tắt chế độ này, nên rê chuột vào widget khi đang gõ ở terminal không cướp phím):

| Phím | Việc làm |
|---|---|
| `↑` / `↓` | chọn thẻ trước / sau |
| `↩` | nhảy tới pane cmux của thẻ (widget vẫn mở) |
| `A` | cho phép (chỉ khi thẻ chờ duyệt và lệnh đã hiện đủ) |
| `D` | mở ô lý do từ chối (chỉ ở thẻ đang hiện nút `Từ chối…`) |
| `R` | mở ô trả lời (session xong, chạy trong cmux; thẻ ngoài cmux thì beep) |
| `1`-`9` | chọn đáp án thứ n của câu hỏi (đánh số liên tục qua các câu hỏi) |
| `⌘↩` | gửi câu trả lời khi mọi câu hỏi đã có lựa chọn |
| `Esc` | đang gõ: thôi gõ (đóng ô, giữ chế độ bàn phím); không gõ: đóng widget và trả phím cho app trước |

Phím không áp dụng cho thẻ đang chọn thì kêu beep. Chế độ bàn phím chỉ bật khi bấm phím tắt mở widget (bấm khi widget đang mở do rê chuột thì chuyển sang chế độ bàn phím thay vì đóng; thẻ đóng khi bấm lại phím tắt, bấm `Esc`, hoặc chuột rời khung nếu chuột đã vào nó, còn thẻ mở bằng phím tắt mà chuột chưa vào thì giữ mở đến khi bấm phím tắt; bấm sang app khác chỉ kết thúc chế độ bàn phím, bấm phím tắt lần nữa thì bật lại); rê chuột vào widget khi đang gõ ở terminal không cướp phím.

- Câu hỏi của Claude (AskUserQuestion): khi session `chờ trả lời` và cmux Feed có câu hỏi đó, thẻ hiện form câu hỏi (thay phần câu trả lời cuối), mỗi câu hỏi là một danh sách dọc: dòng `header` + câu hỏi, rồi mỗi lựa chọn một dòng có số (1–9, đánh số liên tục qua các câu hỏi của thẻ), icon tròn (chọn một) hoặc icon ô vuông (chọn nhiều), tên và `description` luôn hiện trên một dòng (`description` dài bị cắt bằng `…`, đầy đủ nằm trong tooltip), dòng `Khác…` ở cuối mỗi câu hỏi (bấm để thành ô gõ câu trả lời riêng; khi đang gõ ở đó, số/`R`/`↩`/`Esc` đi vào ô, không chọn đáp án; `Esc` chỉ đóng ô, chữ đã gõ được giữ và hiện `Khác: …`), nút `Gửi` (màu xanh lá, cùng màu với `Cho phép`) (chỉ bấm được khi mọi câu hỏi có lựa chọn hoặc chữ `Khác…`) và `còn m:ss` đếm tới hết cửa sổ 120 giây của Feed tính từ lúc câu hỏi được tạo. `Gửi` trả lời qua socket của cmux (`feed.list` rồi `feed.question.reply`, không cần mật khẩu từ ngoài cmux, không gõ phím vào terminal): sau khi gửi thẻ hiện `Đã gửi` đến khi session chạy lại. Hết 120 giây, câu hỏi biến khỏi Feed (đã trả lời ở terminal), gửi lỗi (kêu beep) hoặc hình dạng cmux không nhận (câu hỏi không có lựa chọn) thì chỉ còn nút `Trả lời trong cmux` (nhảy tới pane). Hỗ trợ (đã chạy thật với Claude, haiku): một câu hỏi chọn một, chọn nhiều (gửi các nhãn nối bằng `, `), nhiều câu hỏi, và `Khác…` gõ tự do. Widget chỉ hỏi Feed khi có session `đang chạy` hoặc `chờ trả lời` (không phải chờ duyệt), mỗi giây một lượt; lỗi socket thì tắt tính năng 15 giây rồi thử lại; chỉ trả lời requestId lấy từ `feed.list`. Câu hỏi mới xuất hiện khi session còn `đang chạy` được tính như session vừa chuyển sang chờ (dấu mới, kêu `Funk`, tự mở 5 giây) và không kêu lần nữa khi trạng thái đổi sang `chờ`. Không có file `~/.local/state/cmux/last-socket-path` thì tính năng tắt.
- Không còn session 30 giây thì widget ẩn, có session thì hiện lại; mở app lúc chưa có session nào thì widget ẩn ngay.

Cài (chỉ macOS, không cần Command Line Tools hay build): installer tải bản release đã ghim trong `claude-sessions/release.lock`, kiểm sha256 rồi cài vào `~/Applications/ClaudeSessions.app` (hoặc dùng dmg local nếu đặt `SKILLS_WIDGET_DMG`, không kiểm sha256):

```bash
bash ~/.claude/skills-repo/install.sh --only widget
```

Installer tải bản release ghim trong `claude-sessions/release.lock` (tag `widget-vX.Y.Z` trên GitHub Releases, file `.dmg`), kiểm SHA-256 với giá trị trong lock, rồi tắt app đang chạy, thay bằng bản mới và mở lại. Tải tay từ trang GitHub Release cũng được: kéo `ClaudeSessions.app` vào `~/Applications`. App ký ad-hoc, chưa notarize, nên lần mở đầu macOS chặn: vào System Settings → Privacy & Security → `Open Anyway` (hoặc chuột phải app → Mở).

Build từ nguồn (cần Rust toolchain, `rustup`): `bash ~/.claude/skills-repo/claude-sessions/build.sh` chạy `cargo xtask bundle`, tắt app đang chạy, thay `~/Applications/ClaudeSessions.app` bằng bản mới và in đường dẫn app; chạy `open ~/Applications/ClaudeSessions.app` để mở. Đóng gói bản phát hành: `cd claude-sessions && cargo xtask dist --version X.Y.Z` (ra `target/dist/ClaudeSessions.dmg` kèm `.sha256`).

App tự đăng ký chạy khi đăng nhập. Nếu macOS đòi duyệt (app ký ad-hoc, có thể hỏi lại sau mỗi lần build) thì bật ở System Settings → General → Login Items.

Test (logic + test GUI vẽ offscreen, không mở cửa sổ, không cần quyền Screen Recording):

```bash
cd ~/.claude/skills-repo/claude-sessions && cargo test --workspace                          # logic; test GUI tự bỏ qua
cd ~/.claude/skills-repo/claude-sessions && CLAUDE_SESSIONS_GUI_TESTS=1 cargo test --workspace   # thêm test GUI offscreen, ảnh PNG nằm trong target/snapshots/
```

Cờ môi trường: `CLAUDE_SESSIONS_GUI_TESTS=1` bật test GUI offscreen; `CLAUDE_SESSIONS_FOCUS_TESTS=1` (kèm cờ trước) chạy thêm các ca cần key window hoặc modal thật; `CLAUDE_SESSIONS_PERF_TESTS=1 cargo test --release -p claude-sessions-core --test it performance:: -- --ignored` chạy test hiệu năng của core. Kiểm tra mã: `cargo clippy --workspace --all-targets -- -D warnings` và `cargo fmt --check`.

Ảnh demo trong `claude-sessions/README.md` được tạo lại bằng `bash claude-sessions/screenshots.sh` (render offscreen nền trong suốt, cắt bằng ImageMagick `magick`).

Đo hiệu năng của widget thật bằng `perf.sh` (cần tắt sandbox, mất khoảng 3 phút):

```bash
bash ~/.claude/skills-repo/claude-sessions/perf.sh   # in bảng PASS/FAIL, thoát 1 nếu có dòng FAIL
```

- `perf.sh` build bản bundle (`cargo xtask bundle`), tạo fixture 10 session (~680 MB transcript) trong `claude-sessions/.build/perf-fixture` (gitignored; xoá thư mục này để tạo lại), rồi chạy binary với `CLAUDE_SESSIONS_ROOT` trỏ vào fixture. Khi biến này được đặt, app không đọc Keychain và không đăng ký chạy khi đăng nhập; khi không đặt thì app chạy y như cũ. Trong lúc đo, một pill thứ hai hiện trên màn hình khoảng 2-3 phút. Script không đụng `~/.claude`, Keychain hay app đang cài.
- Hai pha, mỗi pha 60 giây (đổi bằng `PERF_PHASE_SECONDS`): pha idle (không ghi gì) và pha load (ghi thêm vào transcript liên tục). Mỗi dòng của bảng là một chỉ số trong một pha: footprint cuối pha, mức tăng footprint trong pha, CPU trung bình, số wakeup mỗi giây (chỉ pha idle). Ngưỡng cố định (trần các vòng đo Rust sạch × 1.1, nguồn từng ngưỡng ghi ở đầu `perf.sh`) là các biến ở đầu `perf.sh` (`FOOTPRINT_MAX_MB`, `GROWTH_MAX_MB`, `CPU_IDLE_MAX`, `CPU_LOAD_MAX`, `WAKEUPS_MAX`); không sửa ngưỡng để cho qua, chạy lại khi máy rảnh. Trước mỗi pha, script đợi footprint ổn định (hai lần đọc lệch dưới 1 MB, tối đa 30 giây) rồi mới đo; app thoát giữa chừng hoặc một chỉ số không đọc được đều tính là FAIL.
- Quy tắc: mọi thay đổi widget phải chạy `cargo test --workspace` và `perf.sh` trước khi xong việc. Pha load đôi khi vọt lên và FAIL khi máy bận; chạy lại một lần khi máy rảnh trước khi kết luận.

Lịch sử bản Swift (đã gỡ), trước và sau khi tối ưu (cùng máy, `perf.sh` cũ với pha 60 giây, ngưỡng cũ):

| chỉ số | trước | sau | ngưỡng |
|---|---|---|---|
| footprint cuối pha idle (MB) | 94.7 | 96.5 | < 100 |
| tăng footprint pha idle (MB) | 0.0 | 0.0 | < 5 |
| CPU pha idle (%) | 0.93 | 0.33 | < 1 |
| wakeup pha idle (/s) | 0.63 | 0.72 | < 5 |
| footprint cuối pha load (MB) | 94.8 | 97.3 | < 100 |
| tăng footprint pha load (MB) | 0.1 | 0.8 | < 5 |
| CPU pha load (%) | 0.98 | 0.42 | < 2 |
| `refresh()` trung vị trong `swift test` (debug, 10 session) | 1.84 ms | 0.45 ms | < 10 ms |
| byte transcript đọc mỗi refresh ổn định | 0 | 0 | ≤ phần mới ghi |
| mỗi lần refresh ổn định: parse `.json` / đọc `HEAD` / liệt kê thư mục task | 10 / 10 / 10 | 0 / 0 / 0 | không đọc lại gì |

Đẩy thay đổi ngược lên repo (bản đang dùng nằm ở `~/.claude/tools/claude-sessions/`):

```bash
cd ~/.claude/skills-repo
rsync -a --exclude .build ~/.claude/tools/claude-sessions/ claude-sessions/
git add claude-sessions && git commit -m "..." && git push
```

### Tự cho phép lệnh Bash khi bypass

Công tắc `Tự cho phép lệnh Bash khi bypass`: chuột phải → `Cài đặt…` → nhóm `CLAUDE`. Khi công tắc bật, phiên đang chạy bypass (kể cả subagent) không còn dừng chờ bạn bấm khi Claude Code hỏi quyền chạy lệnh
Bash. Phiên không bypass, tool khác `Bash`, `AskUserQuestion` và duyệt plan không bị đụng tới.

- Lệnh có `rm`/`rmdir` chỉ được duyệt khi mọi đích đều an toàn rõ ràng, còn lại Claude Code hỏi như cũ; lệnh xoá bằng
  cách khác (`find -delete`, script) không bị chặn. Luật đầy đủ ở [Settings và hook](#settings-và-hook).
- Mặc định tắt. Việc duyệt do hook làm, nên vẫn chạy khi widget đã đóng.

Dòng dưới công tắc cho biết đang tắt hay bật, lần duyệt gần nhất (giờ, thư mục, lệnh), và báo đỏ khi chưa cài hook hoặc
không đổi được công tắc.

Cần cài hook trước, từ thư mục repo:

```bash
bash install.sh --only auto-approve
```

Chi tiết hook và cách gỡ: mục [Settings và hook](#settings-và-hook).

### Tự nhấn Allow cho Chrome

Chrome hỏi `Allow remote debugging?` cho mỗi kết nối mới của `chrome-devtools-mcp` (cách cài server:
[Chrome DevTools MCP](#chrome-devtools-mcp)). Widget có thể nhấn `Allow` thay bạn: chuột phải → `Cài đặt…` → nhóm
`CHROME` → `Tự nhấn Allow cho Claude`. Mặc định tắt; khi tắt, widget không gọi Accessibility và không mở thread nào
cho việc này.

**Bật lên nghĩa là bỏ chốt chặn cuối của Chrome**: mọi phiên Claude mà widget biết đều vào được Chrome đang đăng nhập
của bạn mà không hỏi, kể cả một `chrome-devtools-mcp` do Claude tự chạy trong tool Bash. Mọi thứ tool Bash của Claude
khởi chạy dưới tên `chrome-devtools-mcp` đều được tính là của Claude, kể cả mã bên thứ ba (ví dụ một npm script).

Hành vi khi bật:

- Một phiên Claude mở kết nối mới, và mọi kết nối đang mở tới cổng debug đều là của Claude, thì widget đợi hộp thoại
  (chờ sẵn 3 giây), chờ 550 ms từ lúc thấy nó (Chrome bỏ qua cú nhấn trong 500 ms đầu), kiểm lại chủ kết nối rồi nhấn
  `Allow` (tối đa 3 lần). Hộp thoại thường đóng sau khoảng 0,7 giây: macOS báo cho widget ngay khi Chrome mở hộp thoại
  (sự kiện Accessibility), và nếu lỡ sự kiện thì nhịp kiểm kết nối 2 giây một lần vẫn bắt được. Nếu Chrome
  bị kéo lên trước thì app bạn đang dùng được đưa trở lại, trừ khi Chrome đã ở trước khoảng 2 giây trở lên.
- Hộp thoại hiện trong cửa sổ của một web app cài từ Chrome (ví dụ TikTok) cũng được nhấn như vậy, và web app bị kéo
  lên trước được tính như Chrome khi đưa app trở lại. Web app vừa mở vài giây trước có thể chưa được nhận ra, phải đợi
  widget quét lại tiến trình.
- Cửa sổ Chrome đang ở Space khác (ví dụ bạn dùng app toàn màn hình) thì widget chỉ thấy hộp thoại trong cửa sổ Chrome
  được dùng gần nhất, và nhấn nhanh như bình thường. Hộp thoại ở cửa sổ khác thì chưa thấy: trong tối đa 60 giây, khi kết nối còn mở, widget vẫn xem lại và nhấn ngay khi thấy (lúc này không đổi app đang ở trước). Thanh báo
  tự động hoá cũng được tìm lại như vậy.
- Thẻ của phiên đang nối với Chrome có dòng xanh `✓ Phiên này đang dùng Chrome` ở bên trái chân thẻ (dòng cuối của thẻ, dưới một đường kẻ mảnh), còn nguyên suốt lúc kết nối còn mở, kể cả sau khi mở lại widget hoặc khi bạn tự nhấn `Allow` (kết nối được tính khi widget đã nhấn cho nó, hoặc có quyền Accessibility và không còn hộp thoại nào đang mở). Dòng mất khi kết nối đóng, đóng Chrome hoặc tắt công tắc. Sau `/clear` dòng ẩn đến khi cuộc trò chuyện mới hoặc một agent của nó dùng Chrome, dù kết nối vẫn mở và Chrome không hỏi `Allow` lại. Mất quyền Accessibility thì phiên mới không được thêm vào, phiên đã hiện giữ tới khi ngắt. Hộp thoại nằm ở Space khác, trong một cửa sổ Chrome không phải cửa sổ dùng gần nhất, thì dòng có thể hiện sớm, trước khi bạn nhấn `Allow`. Dòng dưới công tắc ghi lần gần nhất: giờ và tên phiên,
  hoặc vì sao không nhấn.
- Widget cũng đóng (nút ×) thanh `Chrome is being controlled by automated test software`, kể cả trong cửa sổ web app,
  theo cùng quy tắc chủ kết nối. Đóng rồi thì trong Chrome không còn dấu hiệu nào cho biết Claude đang điều khiển.

Khi nào widget không nhấn (bạn tự quyết trên hộp thoại):

- Có kết nối không phải của Claude tới cổng debug (công cụ khác, IDE, script của bạn). Hộp thoại đã bị coi là lạ thì
  không được nhấn nữa, kể cả khi kết nối lạ đã đóng. Mọi hộp thoại đang mở lúc đó hoặc hiện ra trong 3 giây sau cũng
  được để bạn quyết.
- Hộp thoại vẫn không đóng sau 3 lần nhấn: widget không nhấn hộp đó nữa; hộp thoại khác vẫn được nhấn.
- `chrome-devtools-mcp` không thuộc phiên Claude nào mà widget biết. Phiên không có dòng riêng vì tab của nó đang mở một
  job nền vẫn được tính là của Claude khi tiến trình còn chạy. Một cuộc trò chuyện đang mở ở nhiều tab được tính đủ mọi
  tiến trình đang chạy của nó.
- Đang chạy từ 2 Chrome trở lên và hộp thoại nằm trong cửa sổ của web app (không biết web app thuộc Chrome nào). Thanh
  báo tự động hoá trong cửa sổ đó cũng được để nguyên.
- Chưa cấp quyền điều khiển máy (Accessibility).
- Chrome không dùng giao diện tiếng Anh (widget nhận hộp thoại theo chữ tiếng Anh), hoặc không phải Google Chrome bản
  thường.
- Widget không chạy từ `~/Applications`, hoặc đang chạy với `CLAUDE_SESSIONS_ROOT`.

**Quyền Accessibility**: bật công tắc thì macOS hỏi quyền; hoặc bấm `Mở System Settings` và bật `ClaudeSessions` trong
Privacy & Security → `Device Control and Data Access` (macOS 27; bản trước gọi là `Accessibility`). Bản ký ad-hoc bị coi
là app khác sau mỗi lần build, nên nếu build từ nguồn hãy chạy `signing.sh` một lần (tạo chứng chỉ tự ký trong Keychain
đăng nhập, macOS có thể hỏi mật khẩu), rồi mới build bằng `build.sh` (hai lệnh bên dưới).
Khi macOS hỏi có cho dùng khoá ký không, chọn `Allow`, đừng chọn `Always Allow`: đã `Always Allow` thì tiến trình nào
của bạn cũng ký được một binary thừa hưởng quyền Accessibility. Bản macOS mới có thể ghi nút là `Allow Once`; nếu macOS
hỏi về khoá này khi bạn không chạy `signing.sh` hay build, chọn `Deny`.

```bash
bash ~/.claude/skills-repo/claude-sessions/signing.sh
bash ~/.claude/skills-repo/claude-sessions/build.sh
```

Bản cài từ dmg (`install.sh --only widget`) vẫn ký ad-hoc: sau mỗi lần cài lại phải cấp quyền lại.
