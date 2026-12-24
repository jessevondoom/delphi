// The window's own letters (specs/151 §15.2 item 2). The files are in the app (`public/fonts`, named in `theme.css`); nothing is fetched.

type Face = { load(): Promise<unknown> };

/** How long the window waits for its letters. They come from the app itself in a few milliseconds; this is only so that a file that
 * never answers cannot keep the window empty. */
export const FONTS_WAIT_MS = 3000;

/** Load every face the style sheet names, before anything is drawn, so no text changes its width when a font arrives. A face that
 * cannot be read is left out, and its text is drawn in the machine's font. Never rejects. */
export async function fontsReady(faces: Iterable<Face> | undefined, wait = FONTS_WAIT_MS): Promise<void> {
  if (!faces) return;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<void>((done) => { timer = setTimeout(done, wait); });
  await Promise.race([Promise.allSettled([...faces].map(async (f) => f.load())), late]);
  clearTimeout(timer);
}
