/**
 * How many of the window's pixels one of the page's CSS pixels takes up.
 *
 * Usually 1. On Linux, GNOME's Large Text (or any text scaling) makes
 * WebKitGTK zoom the whole page: at 125% a 380px window shows a page only
 * 304 CSS pixels wide, and a card that measures 182px needs a window 228px
 * tall (issue #10). Windows are sized in the window's pixels, so anything a
 * page measures goes through this first.
 */
export async function pageZoom(): Promise<number> {
  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    const scale = await getCurrentWindow().scaleFactor();
    const zoom = window.devicePixelRatio / scale;
    return Number.isFinite(zoom) && zoom > 0 ? zoom : 1;
  } catch {
    return 1;
  }
}
