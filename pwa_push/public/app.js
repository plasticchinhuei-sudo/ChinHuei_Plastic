(() => {
  const userIdInput = document.getElementById('user-id');
  const deviceLabelInput = document.getElementById('device-label');
  const btnEnable = document.getElementById('btn-enable');
  const btnTest = document.getElementById('btn-test');
  const btnDisable = document.getElementById('btn-disable');
  const bannerInApp = document.getElementById('banner-inapp');
  const bannerInstall = document.getElementById('banner-install');
  const statMode = document.getElementById('stat-mode');
  const statPerm = document.getElementById('stat-perm');
  const statSw = document.getElementById('stat-sw');
  const statEndpoint = document.getElementById('stat-endpoint');
  const diagLog = document.getElementById('diag-log');

  let activeSubscription = null;

  function log(msg) {
    const time = new Date().toLocaleTimeString('vi-VN');
    diagLog.textContent = `[${time}] ${msg}\n` + diagLog.textContent;
  }

  function isIosDevice() {
    return /iPhone|iPad|iPod/i.test(navigator.userAgent) ||
      (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
  }

  function isInAppBrowser() {
    return /Zalo|FBAN|FBAV|Messenger|Line\//i.test(navigator.userAgent);
  }

  function isStandaloneMode() {
    return window.navigator.standalone === true ||
      window.matchMedia('(display-mode: standalone)').matches;
  }

  function urlBase64ToUint8Array(base64String) {
    const padding = '='.repeat((4 - (base64String.length % 4)) % 4);
    const base64 = (base64String + padding).replace(/-/g, '+').replace(/_/g, '/');
    const raw = window.atob(base64);
    const out = new Uint8Array(raw.length);
    for (let i = 0; i < raw.length; i++) {
      out[i] = raw.charCodeAt(i);
    }
    return out;
  }

  function updateUiState() {
    const ios = isIosDevice();
    const standalone = isStandaloneMode();
    const inApp = isInAppBrowser();
    const pushSupported = 'serviceWorker' in navigator && 'PushManager' in window && 'Notification' in window;

    bannerInApp.classList.toggle('hidden', !inApp);
    bannerInstall.classList.toggle('hidden', !(ios && !standalone && !inApp));

    statMode.textContent = standalone
      ? (ios ? 'iOS Standalone (PWA)' : 'Desktop/Android Standalone')
      : (ios ? 'iOS Safari Tab' : 'Web Browser');
    statPerm.textContent = 'Notification' in window ? Notification.permission : 'Không hỗ trợ';

    if (activeSubscription) {
      statEndpoint.textContent = activeSubscription.endpoint.slice(0, 42) + '...';
      btnTest.disabled = false;
      btnDisable.disabled = false;
    } else {
      statEndpoint.textContent = 'Chưa đăng ký';
      btnTest.disabled = true;
      btnDisable.disabled = true;
    }

    if (!pushSupported) {
      btnEnable.disabled = true;
    }
  }

  async function init() {
    const savedUser = localStorage.getItem('mn_push_user_id');
    const savedLabel = localStorage.getItem('mn_push_device_label');
    if (savedUser) userIdInput.value = savedUser;
    if (savedLabel) deviceLabelInput.value = savedLabel;

    if (!('serviceWorker' in navigator)) {
      statSw.textContent = 'Không hỗ trợ';
      updateUiState();
      log('Trình duyệt không hỗ trợ Service Worker.');
      return;
    }

    try {
      const reg = await navigator.serviceWorker.register('/sw.js', { scope: '/' });
      statSw.textContent = reg.active ? 'Active' : 'Registered';
      if ('PushManager' in window) {
        activeSubscription = await reg.pushManager.getSubscription();
      }
      log('Service Worker sẵn sàng.');
    } catch (err) {
      statSw.textContent = 'Lỗi';
      log(`Lỗi đăng ký SW: ${err.message || err}`);
    }

    updateUiState();
  }

  btnEnable.addEventListener('click', async () => {
    try {
      btnEnable.disabled = true;

      if (!('Notification' in window) || !('PushManager' in window)) {
        log('Thiết bị chưa hỗ trợ Web Push (trên iPhone cần mở từ icon ngoài Màn hình chính).');
        return;
      }

      const permission = await Notification.requestPermission();
      statPerm.textContent = permission;
      if (permission !== 'granted') {
        log(`Quyền thông báo chưa được cấp: ${permission}`);
        return;
      }

      const reg = await navigator.serviceWorker.ready;
      const keyRes = await fetch('/api/vapid-key');
      const keyJson = await keyRes.json();
      if (!keyRes.ok || !keyJson.publicKey) {
        throw new Error(keyJson.error || 'Không lấy được VAPID public key');
      }

      let sub = await reg.pushManager.getSubscription();
      if (!sub) {
        sub = await reg.pushManager.subscribe({
          userVisibleOnly: true,
          applicationServerKey: urlBase64ToUint8Array(keyJson.publicKey),
        });
      }

      const userId = (userIdInput.value || 'default').trim() || 'default';
      const deviceLabel = (deviceLabelInput.value || '').trim();
      localStorage.setItem('mn_push_user_id', userId);
      localStorage.setItem('mn_push_device_label', deviceLabel);

      const saveRes = await fetch('/api/subscribe', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          userId,
          deviceLabel,
          subscription: sub.toJSON(),
        }),
      });
      const saveJson = await saveRes.json();
      if (!saveRes.ok || !saveJson.ok) {
        throw new Error(saveJson.error || 'Lưu subscription thất bại');
      }

      activeSubscription = sub;
      log(`Đã bật thông báo cho userId="${userId}".`);
    } catch (err) {
      log(`Lỗi bật thông báo: ${err.message || err}`);
    } finally {
      btnEnable.disabled = false;
      updateUiState();
    }
  });

  btnTest.addEventListener('click', async () => {
    if (!activeSubscription) return;
    try {
      btnTest.disabled = true;
      log('Đã đặt lịch gửi test sau 5 giây. Bạn có thể khóa màn hình iPhone ngay...');
      const res = await fetch('/api/test-self', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          endpoint: activeSubscription.endpoint,
          delaySec: 5,
          title: 'MN Door - Test thanh cong',
          body: 'Thong bao Push Web tu Cloudflare Workers da hoat dong!',
        }),
      });
      const json = await res.json();
      if (!res.ok || !json.ok) {
        throw new Error(json.error || `HTTP ${res.status}`);
      }
      log(`Gửi test thành công (HTTP ${json.status}).`);
    } catch (err) {
      log(`Lỗi test push: ${err.message || err}`);
    } finally {
      updateUiState();
    }
  });

  btnDisable.addEventListener('click', async () => {
    if (!activeSubscription) return;
    try {
      btnDisable.disabled = true;
      const endpoint = activeSubscription.endpoint;
      await fetch('/api/unsubscribe', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ endpoint }),
      });
      await activeSubscription.unsubscribe();
      activeSubscription = null;
      log('Đã hủy đăng ký thông báo.');
    } catch (err) {
      log(`Lỗi hủy đăng ký: ${err.message || err}`);
    } finally {
      updateUiState();
    }
  });

  init();
})();
