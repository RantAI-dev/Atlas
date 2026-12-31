/** The sign of Atlas. Its size comes from around it: `size-4.5`. */
export function Mark({ className }: { className: string }) {
  return (
    <svg viewBox="0 0 18 18" aria-hidden="true" className={className}>
      <path d="M9 1.2 16.4 16.4h-4.3L9 9.6 5.9 16.4H1.6z" className="fill-link" />
      <path d="M6.9 14.2h4.2l1 2.2H5.9z" fill="currentColor" />
    </svg>
  );
}
