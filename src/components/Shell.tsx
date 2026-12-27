import { NavLink, Outlet } from "react-router";
import { ChartLine, Layers, MessagesSquare, RotateCcw, Settings, type LucideIcon } from "lucide-react";
import { useSettings } from "@/lib/settings";
import { useApplyTheme } from "@/lib/theme";
import { LevelPrompt } from "@/components/LevelPrompt";

const NAV: { to: string; label: string; icon: LucideIcon }[] = [
  { to: "/review", label: "Review", icon: RotateCcw },
  { to: "/conversations", label: "Conversations", icon: MessagesSquare },
  { to: "/cards", label: "Cards", icon: Layers },
  { to: "/progress", label: "Progress", icon: ChartLine },
];

function RailLink({ to, label, icon: Icon, end }: { to: string; label: string; icon: LucideIcon; end?: boolean }) {
  return (
    <NavLink
      to={to}
      end={end}
      className="group flex items-center gap-2.5 rounded-sm px-2.5 py-2 text-[13px] text-muted-foreground transition-colors hover:bg-ink-1 aria-[current=page]:font-semibold aria-[current=page]:text-brand"
    >
      <Icon size={16} strokeWidth={2} className="text-icon group-aria-[current=page]:text-brand" />
      <span>{label}</span>
    </NavLink>
  );
}

export function Shell() {
  const settings = useSettings();
  useApplyTheme(settings.data?.theme);

  return (
    <div className="grid h-dvh grid-cols-[200px_1fr]">
      <nav className="flex flex-col gap-0.5 border-r border-line bg-canvas px-2 pt-5 pb-4">
        {NAV.map((n) => (
          <RailLink key={n.to} {...n} />
        ))}
        <div className="grow" />
        <RailLink to="/settings" label="Settings" icon={Settings} />
      </nav>
      <main className="relative flex min-h-0 flex-col overflow-auto">
        {settings.isError ? (
          <p className="m-auto text-destructive">Couldn't load settings: {String(settings.error)}</p>
        ) : (
          <Outlet />
        )}
      </main>
      {settings.data && <LevelPrompt settings={settings.data} />}
    </div>
  );
}
