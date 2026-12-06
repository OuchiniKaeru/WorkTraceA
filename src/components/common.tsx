import type { ReactNode } from "react";

export function Card({ title, children, extra }: { title?: string; children: ReactNode; extra?: ReactNode }) {
  return (
    <section className="card">
      {title && <h2>{title}</h2>}
      {extra}
      {children}
    </section>
  );
}

export function Empty({ message = "データがありません" }: { message?: string }) {
  return <div className="empty">{message}</div>;
}

export function Badge({ children, tone }: { children: ReactNode; tone?: "good" | "warn" | "bad" }) {
  return <span className={`badge ${tone ?? ""}`}>{children}</span>;
}

export function ErrorBox({ message }: { message: string | null }) {
  return message ? <div className="error">{message}</div> : null;
}

export function formatTime(ms: number | null | undefined): string {
  if (!ms) return "—";
  return new Date(ms).toLocaleString("ja-JP");
}

export function formatDuration(ms: number | null | undefined): string {
  if (!ms) return "—";
  const minutes = Math.round(ms / 60_000);
  if (minutes < 60) return `${minutes}分`;
  return `${Math.floor(minutes / 60)}時間${minutes % 60}分`;
}
