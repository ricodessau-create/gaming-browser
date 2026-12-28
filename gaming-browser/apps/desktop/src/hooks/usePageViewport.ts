import { useEffect } from "react";
import { isTauri, setPageBounds } from "../bridge/transport";

/**
 * Meldet die Fläche des Elements an die Desktop-App, damit die native
 * Webseiten-Webview genau dort liegt. Außerhalb von Tauri ohne Wirkung.
 */
export function usePageViewport(element: HTMLElement | null, side = false) {
  useEffect(() => {
    if (!isTauri || !element) return;

    let frame = 0;

    const report = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        const rect = element.getBoundingClientRect();

        const bounds = {
          x: Math.max(0, rect.left),
          y: Math.max(0, rect.top),
          width: Math.max(1, rect.width),
          height: Math.max(1, rect.height)
        };
        void setPageBounds(bounds, side).catch(() => undefined);
      });
    };

    const observer = new ResizeObserver(report);
    observer.observe(element);
    window.addEventListener("resize", report);
    report();

    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      window.removeEventListener("resize", report);
    };
  }, [element, side]);
}
