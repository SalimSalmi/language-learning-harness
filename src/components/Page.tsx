import type { ReactNode } from "react";

/** A screen's sticky title bar and centred column. */
export function Page({ title, children }: { title: ReactNode; children: ReactNode }) {
  return (
    <>
      <header className="sticky top-0 z-10 border-b border-line bg-background/90 px-6 py-3.5 font-semibold backdrop-blur-md">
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
