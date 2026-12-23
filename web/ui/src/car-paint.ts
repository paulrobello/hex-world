// The player's car paint (owner, 2026-12-23): C changes it at the wheel, and it is kept per viewer in
// localStorage, outside the world save, like the walk speed. Free of the DOM so Node tests read it.
import { CAR_PAINTS, type CarPaint } from "./bridge.ts";

export const CAR_PAINT_KEY = "hexWorld.carPaint";

/** A stored paint, or null when nothing or no paint of that name is stored. */
export const storedCarPaint = (raw: string | null): CarPaint | null => CAR_PAINTS.find((p) => p === raw) ?? null;

export const carPaintCommand = (paint: CarPaint): { cmd: "set_car_paint"; paint: CarPaint } => ({
  cmd: "set_car_paint",
  paint,
});
