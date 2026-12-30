/** Lines in the shape of what is coming. They appear after a moment, so a quick answer never flashes. */
export function Loading() {
  return (
    <div role="status" aria-label="Loading" className="appear-late border-line border-t">
      {["w-2/5", "w-1/4", "w-1/3", "w-1/5"].map((width) => (
        <div key={width} className="flex h-12 items-center border-line border-b">
          <div className={`h-3 rounded-control bg-sunken ${width}`} />
        </div>
      ))}
    </div>
  );
}
