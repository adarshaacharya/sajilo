/**
 * Which download a visitor most likely wants. Apple Silicon versus Intel
 * cannot be read from the user agent, so a WebGL renderer string is tried
 * first and Apple Silicon is assumed when it says nothing — that is most Macs
 * now. Shared by the hero's big button and the Download button in the nav, so
 * the two never offer different files.
 */
export interface Detected {
  platform: string;
  label: string;
}

export function detectPlatform(): Detected {
  const ua = navigator.userAgent;
  if (/Windows/.test(ua)) return { platform: "windows", label: "Download for Windows" };
  if (/Linux/.test(ua) && !/Android/.test(ua)) {
    return { platform: "linux-appimage", label: "Download for Linux" };
  }
  if (!/Macintosh/.test(ua)) return { platform: "macos-arm64", label: "Download for macOS" };
  let arm = true;
  try {
    const gl = document.createElement("canvas").getContext("webgl");
    const dbg = gl?.getExtension("WEBGL_debug_renderer_info");
    const renderer = dbg ? String(gl?.getParameter(dbg.UNMASKED_RENDERER_WEBGL)) : "";
    if (/Intel|AMD|Radeon|NVIDIA/i.test(renderer) && !/Apple/i.test(renderer)) arm = false;
  } catch {}
  return arm
    ? { platform: "macos-arm64", label: "Download for macOS" }
    : { platform: "macos-x64", label: "Download for macOS (Intel)" };
}

/** A phone or a tablet, which Sajilo doesn't run on. An iPad says that it is a
 * Mac, but no Mac has a touch screen. */
export function onPhone(): boolean {
  const ua = navigator.userAgent;
  return /Android|iPhone|iPad|iPod/.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1);
}
