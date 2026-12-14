export const REGISTER_HTML = `<!DOCTYPE html>
<html lang="vi">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>CHIN HUEI Door Studio — Đăng Ký Tài Khoản Độc Lập</title>
  <link rel="preconnect" href="https://fonts.googleapis.com" />
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
  <link href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=Montserrat:wght@700&display=swap" rel="stylesheet" />
  <style>
    :root {
      --bg: #f4f5f7;
      --panel: #ffffff;
      --panel-sub: #f8f8f8;
      --ink: #262626;
      --muted: #6b7280;
      --line: #e1e1e1;
      --line-dark: #b8bdc4;
      --red: #e10009;
      --red-dark: #b80007;
      --navy: #33449c;
      --navy-dark: #26337a;
      --nav-bg: #4a4f54;
      --good: #16a34a;
      --good-bg: #eaf8f0;
      --danger: #b20000;
      --danger-bg: #fef2f2;
    }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      background: var(--bg);
      color: var(--ink);
      font-family: 'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif;
      font-size: 13px;
      line-height: 1.5;
    }
    .topbar {
      display: flex;
      align-items: center;
      justify-content: space-between;
      background: var(--nav-bg);
      color: #fff;
      min-height: 54px;
      border-bottom: 2px solid var(--red);
      padding-right: 16px;
    }
    .brand-box {
      background: #fff;
      color: var(--ink);
      padding: 8px 18px;
      display: flex;
      flex-direction: column;
      justify-content: center;
      border-right: 1px solid var(--line);
      min-width: 230px;
      min-height: 52px;
    }
    .brand-title {
      font-family: 'Montserrat', sans-serif;
      font-weight: 700;
      font-size: 15px;
      color: var(--red);
      line-height: 1.1;
    }
    .brand-sub {
      font-size: 10px;
      font-weight: 700;
      color: var(--navy-dark);
      letter-spacing: 0.06em;
      margin-top: 2px;
    }
    .nav-link {
      color: #fff;
      text-decoration: none;
      font-size: 12px;
      font-weight: 600;
      padding: 6px 12px;
      border: 1px solid rgba(255,255,255,0.28);
      border-radius: 5px;
    }
    .nav-link:hover { background: rgba(255,255,255,0.14); }
    .wrap {
      max-width: 460px;
      margin: 36px auto;
      padding: 0 16px;
    }
    .card {
      background: var(--panel);
      border: 1px solid var(--line);
      border-radius: 10px;
      overflow: hidden;
      box-shadow: 0 10px 28px rgba(0, 0, 0, 0.06);
    }
    .card-head {
      background: var(--panel-sub);
      border-bottom: 1px solid var(--line);
      padding: 16px 20px;
    }
    .card-head h1 {
      margin: 0;
      font-family: 'Montserrat', sans-serif;
      font-size: 16px;
      color: var(--ink);
    }
    .card-head p {
      margin: 4px 0 0;
      font-size: 12px;
      color: var(--muted);
    }
    .card-body { padding: 18px 20px 22px; }
    .field { margin-bottom: 12px; }
    label {
      display: block;
      font-size: 11px;
      font-weight: 700;
      color: var(--muted);
      margin-bottom: 4px;
      text-transform: uppercase;
    }
    input {
      width: 100%;
      padding: 9px 11px;
      border: 1px solid var(--line-dark);
      border-radius: 6px;
      font-size: 13px;
      font-family: inherit;
      background: #fff;
      color: var(--ink);
    }
    input:focus {
      outline: none;
      border-color: var(--navy);
      box-shadow: 0 0 0 2px rgba(51, 68, 156, 0.14);
    }
    .btn-submit {
      width: 100%;
      padding: 10px 14px;
      border: 0;
      border-radius: 6px;
      background: var(--red);
      color: #fff;
      font-family: 'Montserrat', sans-serif;
      font-weight: 700;
      font-size: 13px;
      cursor: pointer;
      margin-top: 4px;
    }
    .btn-submit:hover { background: var(--red-dark); }
    .btn-submit:disabled { opacity: 0.6; cursor: not-allowed; }
    .alert {
      margin-top: 12px;
      padding: 10px 12px;
      border-radius: 6px;
      font-size: 12px;
      display: none;
    }
    .alert.ok { display: block; background: var(--good-bg); color: #166534; border: 1px solid #86efac; }
    .alert.err { display: block; background: var(--danger-bg); color: var(--danger); border: 1px solid #fca5a5; }
    .hint-box {
      margin-top: 14px;
      padding: 10px 12px;
      background: var(--panel-sub);
      border: 1px solid var(--line);
      border-radius: 6px;
      font-size: 12px;
      color: var(--muted);
    }
    code {
      background: #eef1fa;
      color: var(--navy-dark);
      padding: 1px 5px;
      border-radius: 4px;
      font-weight: 600;
    }
  </style>
</head>
<body>
  <header class="topbar">
    <div class="brand-box">
      <div class="brand-title">CHIN HUEI</div>
      <div class="brand-sub">DOOR STUDIO • ĐĂNG KÝ TÀI KHOẢN</div>
    </div>
    <div style="display:flex;gap:8px;flex-wrap:wrap;">
      <a class="nav-link" href="/orders">Đặt Hàng (/orders)</a>
      <a class="nav-link" href="/m">Check QR (/m)</a>
      <a class="nav-link" href="/track">Tiến Độ (/track)</a>
    </div>
  </header>

  <main class="wrap">
    <section class="card">
      <div class="card-head">
        <h1>Đăng Ký Tài Khoản Bằng Gmail</h1>
        <p>Nhập Gmail để đăng ký và nhận email xác nhận. Sau khi xác nhận, tài khoản mặc định ở chế độ Chỉ Xem cho tới khi Admin cấp quyền.</p>
      </div>
      <div class="card-body">
        <form id="registerForm">
          <div class="field">
            <label for="regAccountId">Địa chỉ Gmail / Email *</label>
            <input id="regAccountId" type="email" required placeholder="VD: tenban@gmail.com" autocomplete="email" />
          </div>
          <div class="field">
            <label for="regFullName">Họ và tên *</label>
            <input id="regFullName" type="text" minlength="2" required placeholder="VD: Nguyễn Văn A" />
          </div>
          <div class="field">
            <label for="regPhone">Số điện thoại</label>
            <input id="regPhone" type="text" placeholder="Tùy chọn (VD: 0909123456)" />
          </div>
          <div class="field">
            <label for="regPassword">Mật khẩu * (tối thiểu 4 ký tự)</label>
            <input id="regPassword" type="password" minlength="4" required placeholder="Nhập mật khẩu..." autocomplete="new-password" />
          </div>
          <div class="field">
            <label for="regPasswordConfirm">Nhập lại mật khẩu *</label>
            <input id="regPasswordConfirm" type="password" minlength="4" required placeholder="Nhập lại mật khẩu..." autocomplete="new-password" />
          </div>
          <button id="regSubmitBtn" class="btn-submit" type="submit">ĐĂNG KÝ &amp; GỬI XÁC NHẬN GMAIL</button>
        </form>

        <div id="regAlert" class="alert"></div>

        <div id="verifyStepBox" style="display:none;margin-top:14px;padding:14px;border:1.5px solid #cbd5e1;border-radius:10px;background:#f8fafc;">
          <div style="font-weight:800;font-size:13.5px;color:#0f172a;margin-bottom:6px;">Bước 2: Mở Gmail &amp; bấm link xác nhận</div>
          <div id="verifyEmailDisplay" style="font-size:12.5px;color:#334155;margin-bottom:8px;"></div>
          <div style="font-size:12.5px;color:#334155;line-height:1.5;margin-bottom:10px;">
            Mở hộp thư Gmail của bạn và bấm nút <strong>Xác Nhận Gmail Ngay</strong> trong thư là hoàn tất (kiểm tra thêm mục Thư rác/Spam nếu chưa thấy).
          </div>
          <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap;">
            <button id="resendEmailBtn" type="button" style="padding:7px 12px;border:1px solid #cbd5e1;border-radius:6px;background:#fff;color:#1e293b;font-weight:600;font-size:12px;cursor:pointer;">↻ Gửi lại email xác nhận</button>
            <a href="/orders" style="font-size:12px;font-weight:700;color:#b91c1c;text-decoration:none;">Đăng nhập sau khi xác nhận →</a>
          </div>
        </div>

        <div class="hint-box">
          Tài khoản tự đăng ký mặc định ở chế độ <strong>Chỉ Xem (<code>viewer</code>)</strong>, không thể tạo/sửa đơn hay quét QR công đoạn cho đến khi Super Admin (<code>plasticchinhuei@gmail.com</code>) cấp quyền.
        </div>
      </div>
    </section>
  </main>

  <script>
    (function () {
      var form = document.getElementById('registerForm');
      var alertBox = document.getElementById('regAlert');
      var submitBtn = document.getElementById('regSubmitBtn');
      var verifyBox = document.getElementById('verifyStepBox');
      var verifyEmailDisplay = document.getElementById('verifyEmailDisplay');
      var resendEmailBtn = document.getElementById('resendEmailBtn');
      var pendingEmail = '';

      function showAlert(msg, isErr) {
        alertBox.className = 'alert ' + (isErr ? 'err' : 'ok');
        alertBox.innerHTML = msg;
      }

      form.addEventListener('submit', async function (e) {
        e.preventDefault();
        var accountId = document.getElementById('regAccountId').value.trim().toLowerCase();
        var fullName = document.getElementById('regFullName').value.trim();
        var phone = document.getElementById('regPhone').value.trim();
        var password = document.getElementById('regPassword').value;
        var confirm = document.getElementById('regPasswordConfirm').value;

        if (!/^[^\\s@]+@[^\\s@]+\\.[^\\s@]{2,}$/.test(accountId)) {
          showAlert('Vui lòng nhập địa chỉ Gmail / Email hợp lệ (VD: tenban@gmail.com).', true);
          return;
        }
        if (password.length < 4) {
          showAlert('Mật khẩu phải có ít nhất 4 ký tự.', true);
          return;
        }
        if (password !== confirm) {
          showAlert('Mật khẩu nhập lại không khớp.', true);
          return;
        }

        submitBtn.disabled = true;
        try {
          var res = await fetch('/api/v1/auth/register', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              account_id: accountId,
              full_name: fullName,
              phone: phone,
              password: password
            })
          });
          var data = await res.json();
          if (!res.ok || !data.ok) {
            throw new Error(data.error || ('Lỗi HTTP ' + res.status));
          }
          pendingEmail = data.account_id;
          verifyEmailDisplay.innerHTML = 'Gmail chờ xác nhận: <strong>' + pendingEmail + '</strong>';
          verifyBox.style.display = 'block';
          showAlert(
            'Đăng ký thành công (quyền mặc định: <strong>Chỉ Xem</strong>)!<br/>' + (data.mail_notice || ''),
            false
          );
          form.reset();
        } catch (err) {
          showAlert(err.message || 'Đăng ký thất bại.', true);
        } finally {
          submitBtn.disabled = false;
        }
      });

      resendEmailBtn.addEventListener('click', async function () {
        if (!pendingEmail) return;
        resendEmailBtn.disabled = true;
        try {
          var res = await fetch('/api/v1/auth/resend-verification', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ email: pendingEmail })
          });
          var data = await res.json();
          if (!res.ok || !data.ok) throw new Error(data.error || 'Gửi lại thất bại');
          showAlert(data.mail_notice || 'Đã gửi lại email xác nhận.', false);
        } catch (err) {
          showAlert(err.message || 'Gửi lại email thất bại.', true);
        } finally {
          resendEmailBtn.disabled = false;
        }
      });
    })();
  </script>
</body>
</html>`;
