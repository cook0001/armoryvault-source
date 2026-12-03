function isWindowsRuntime(): boolean {
  if (typeof window !== 'undefined' && typeof window.api?.getPlatform === 'function') {
    const plat = window.api.getPlatform();
    if (plat === 'win32' || plat === 'windows') return true;
    if (plat === 'darwin' || plat === 'linux') return false;
  }
  if (typeof navigator !== 'undefined') {
    const ua = `${navigator.platform || ''} ${navigator.userAgent || ''}`.toLowerCase();
    return ua.includes('win');
  }
  return false;
}

/**
 * Formats image paths into local-file:// (or http://local-file.localhost on Windows WebView2)
 * URIs with optional thumbnail query parameters.
 * When isThumb is true, requests ?thumb=1 so the Rust protocol handler serves the
 * encrypted thumbnail instead of decrypting the full-resolution image.
 */
export const getLocalImageUrl = (path?: string | null, isThumb = false): string => {
  if (!path) return '';
  let url = path.trim();

  // If already a remote URL or data/blob URI, return as-is
  if (
    url.startsWith('http://') ||
    url.startsWith('https://') ||
    url.startsWith('data:') ||
    url.startsWith('blob:')
  ) {
    return url;
  }

  // Strip redundant local-file:// and file:// prefixes and normalize backslashes
  url = url.replace(/^local-file:\/\/localhost\/?/i, '');
  url = url.replace(/^local-file:\/+/i, '');
  url = url.replace(/^file:\/\/localhost\/?/i, '');
  url = url.replace(/^file:\/+/i, '');
  url = url.replace(/\\/g, '/');

  // Ensure leading slash for Unix paths, preserve Windows drive prefix (e.g. C:/...)
  if (!url.startsWith('/') && !/^[a-zA-Z]:\//.test(url)) {
    url = `/${url}`;
  }

  const normalizedPath = url.startsWith('/') ? url : `/${url}`;
  const encodedPath = normalizedPath
    .split('/')
    .map((seg, idx) => (idx === 1 && /^[a-zA-Z]:$/.test(seg) ? seg : encodeURIComponent(seg)))
    .join('/');

  const origin = isWindowsRuntime()
    ? 'http://local-file.localhost'
    : 'local-file://localhost';
  const base = `${origin}${encodedPath}`;
  return isThumb ? `${base}?thumb=1` : base;
};
