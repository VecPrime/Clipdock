import type { ReactNode } from "react";

const icon = (children: ReactNode) =>
  function Icon({ size = 16 }: { size?: number }) {
    return (
      <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
        {children}
      </svg>
    );
  };

export const Close = icon(<path d="M6 6l12 12M18 6L6 18" />);
export const Minus = icon(<path d="M5 12h14" />);
export const Square = icon(<rect x="5" y="5" width="14" height="14" rx="2" />);
export const Folder = icon(<path d="M3 7a2 2 0 0 1 2-2h4l2 2.5h8a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />);
export const Retry = icon(<path d="M4 12a8 8 0 1 0 2.6-5.9M4 4v4.5h4.5" />);
export const Download = icon(<path d="M12 4v11M7 10.5l5 5 5-5M5 20h14" />);
export const Sliders = icon(<path d="M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5" />);
export const Alert = icon(<path d="M12 8v5M12 16.5v.01M12 3l9.5 17h-19z" />);
export const Link = icon(<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1" />);
