import { createContext, useContext, type ReactNode } from 'react';

/** The group the open page belongs to: its picture, drawn on 16 by 16, and its colour. */
export const Here = createContext<{ icon: string; tone: string } | null>(null);

export function PageTitle({ children }: { children: ReactNode }) {
  const here = useContext(Here);
  return (
    <h1>
      {here && (
        <span className="tile" data-tone={here.tone} aria-hidden>
          <svg viewBox="0 0 16 16" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round">
            <path d={here.icon} />
          </svg>
        </span>
      )}
      {children}
    </h1>
  );
}
