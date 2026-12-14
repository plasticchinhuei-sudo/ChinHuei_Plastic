/**
 * Google Apps Script — Gmail Relay cho tài khoản plasticchinhuei@gmail.com
 *
 * Hướng dẫn cài đặt (2 phút, miễn phí 100%):
 * 1. Đăng nhập Gmail: plasticchinhuei@gmail.com -> mở https://script.google.com -> Tạo Dự án mới.
 * 2. Dán toàn bộ đoạn code bên dưới vào Code.gs, đổi SHARED_SECRET khớp với biến MAIL_WEBHOOK_SECRET trên Cloudflare.
 * 3. Bấm Triển khai (Deploy) -> Triển khai mới (New deployment) -> Loại: Ứng dụng web (Web app):
 *    - Thực thi với tư cách: Tôi (plasticchinhuei@gmail.com)
 *    - Ai có quyền truy cập: Bất kỳ ai (Anyone)
 * 4. Copy URL Web App vừa tạo, nạp vào Cloudflare Worker bằng lệnh:
 *    npx wrangler secret put MAIL_WEBHOOK_URL
 *    npx wrangler secret put MAIL_WEBHOOK_SECRET
 */
var SHARED_SECRET = 'CHANGE_ME_TO_MATCH_MAIL_WEBHOOK_SECRET';

function doPost(e) {
  try {
    var payload = JSON.parse((e && e.postData && e.postData.contents) || '{}');
    if (SHARED_SECRET && payload.secret !== SHARED_SECRET) {
      return ContentService
        .createTextOutput(JSON.stringify({ ok: false, error: 'Unauthorized' }))
        .setMimeType(ContentService.MimeType.JSON);
    }
    var to = String(payload.to || '').trim();
    var subject = String(payload.subject || '[CHIN HUEI] Xác nhận tài khoản').trim();
    var textBody = String(payload.text || '').trim();
    var htmlBody = String(payload.html || '').trim();
    if (!to) {
      return ContentService
        .createTextOutput(JSON.stringify({ ok: false, error: 'Missing recipient' }))
        .setMimeType(ContentService.MimeType.JSON);
    }
    GmailApp.sendEmail(to, subject, textBody, {
      name: 'CHIN HUEI Door Studio',
      htmlBody: htmlBody || undefined
    });
    return ContentService
      .createTextOutput(JSON.stringify({ ok: true, to: to }))
      .setMimeType(ContentService.MimeType.JSON);
  } catch (err) {
    return ContentService
      .createTextOutput(JSON.stringify({ ok: false, error: String(err) }))
      .setMimeType(ContentService.MimeType.JSON);
  }
}
