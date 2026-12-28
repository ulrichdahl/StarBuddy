/** A skull for a kill (combat.rs): in the status window's notice and Home's events.
 *  Drawn, so it looks the same on every system font. */
export function Skull({ className }: { className?: string }) {
  return (
    <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
      <path
        fill="currentColor"
        fillRule="evenodd"
        d="M12 2C6.9 2 3 5.7 3 10.4c0 2.7 1.3 4.9 3.3 6.3V20a1 1 0 0 0 1 1h1.7v-2h1.6v2h2.8v-2h1.6v2h1.7a1 1 0 0 0 1-1v-3.3c2-1.4 3.3-3.6 3.3-6.3C21 5.7 17.1 2 12 2Zm-3.6 7.2a2.1 2.1 0 1 1 0 4.2 2.1 2.1 0 0 1 0-4.2Zm7.2 0a2.1 2.1 0 1 1 0 4.2 2.1 2.1 0 0 1 0-4.2ZM12 13.6l1.3 2.4h-2.6l1.3-2.4Z"
      />
    </svg>
  );
}
