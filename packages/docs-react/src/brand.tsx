import logoDark from "./assets/logo-mark-dark.svg";
import logo from "./assets/logo-mark.svg";
import mark from "./assets/mark.svg";
import { cn } from "./ui/utils.js";

/** The Bluefox square mark icon, bundled cleanly inside `@bluefox/docs-react`. */
export function DocsMark({
  className,
  alt = "",
}: {
  className?: string;
  alt?: string;
}) {
  return (
    <img
      src={mark}
      alt={alt}
      aria-hidden={alt ? undefined : true}
      draggable={false}
      className={cn("size-10 shrink-0 select-none p-1", className)}
    />
  );
}

/** The Bluefox mark with the wordmark beside it, switching automatically with theme. */
export function DocsWordmark({ className }: { className: string }) {
  return (
    <>
      <img
        src={logo}
        alt="Bluefox"
        draggable={false}
        className={cn("bluefox-light-only select-none", className)}
      />
      <img
        src={logoDark}
        alt="Bluefox"
        draggable={false}
        className={cn("bluefox-dark-only select-none", className)}
      />
    </>
  );
}
