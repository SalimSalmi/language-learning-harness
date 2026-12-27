import type { ReactNode } from "react";

/** A screen's sticky title bar and centred column. */
export function Page({ title, children }: { title: ReactNode; children: ReactNode }) {
  return (
    <>
      {/* Also the window's drag handle, since there's no title bar. Same height as the rail's button strip. */}
      <header
        data-tauri-drag-region
        className="sticky top-0 z-10 flex h-12 shrink-0 items-center border-b border-line bg-background/90 px-6 font-semibold backdrop-blur-md select-none"
      >
        {title}
      </header>
      <div className="mx-auto flex w-full max-w-[640px] flex-1 flex-col gap-3 px-4 pt-6 pb-24">{children}</div>
    </>
  );
}

/** Placeholder for a screen whose content arrives in a later phase. */
export function Empty({ children }: { children: ReactNode }) {
  return <p className="m-auto text-center text-muted-foreground">{children}</p>;
}
