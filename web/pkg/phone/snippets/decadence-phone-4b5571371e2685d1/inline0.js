
let _gx = 0.0;
let _gy = 0.0;
let _gyroBound = false;
let _gyroPermAsked = false;

function _bindGyro() {
  if (_gyroBound || typeof window === 'undefined') return;
  _gyroBound = true;
  window.addEventListener('deviceorientation', (e) => {
    if (typeof e.gamma === 'number' && isFinite(e.gamma)) {
      _gx = Math.max(-1, Math.min(1, e.gamma / 34.0));
    }
    if (typeof e.beta === 'number' && isFinite(e.beta)) {
      // Center around natural ~45 deg phone holding pitch
      _gy = Math.max(-1, Math.min(1, (e.beta - 45.0) / 36.0));
    }
  }, { passive: true });
}

export function gyro_init() {
  try {
    if (typeof DeviceOrientationEvent !== 'undefined' && typeof DeviceOrientationEvent.requestPermission !== 'function') {
      _bindGyro();
    }
  } catch (_) {}
}

export function gyro_request_permission() {
  try {
    if (_gyroBound) return;
    if (typeof DeviceOrientationEvent !== 'undefined' && typeof DeviceOrientationEvent.requestPermission === 'function') {
      if (_gyroPermAsked) return;
      _gyroPermAsked = true;
      DeviceOrientationEvent.requestPermission()
        .then((res) => { if (res === 'granted') _bindGyro(); })
        .catch(() => {});
    } else {
      _bindGyro();
    }
  } catch (_) {}
}

export function read_gyro_x() { return _gx; }
export function read_gyro_y() { return _gy; }

export function safe_vibrate(ms) {
  try {
    if (typeof navigator !== 'undefined' && typeof navigator.vibrate === 'function') {
      navigator.vibrate(ms);
    }
  } catch (_) {}
}
