// Which manufacturer skin the system screens will look like, so the setup
// illustrations can match them.
import type { DeviceInfo } from "./api";

export type Skin = "pixel" | "samsung" | "xiaomi" | "oppo" | "legacy";

export const skinNames: Record<Skin, string> = {
  pixel: "Android",
  samsung: "Samsung One UI",
  xiaomi: "Xiaomi HyperOS / MIUI",
  oppo: "ColorOS / OxygenOS / realme UI",
  legacy: "Android 7",
};

export function detectSkin(device: DeviceInfo | null | undefined): Skin {
  if (!device) return "pixel";
  // Before Android 8 the switch is the global "Unknown sources".
  if (device.sdkInt > 0 && device.sdkInt < 26) return "legacy";
  const maker = `${device.manufacturer} ${device.brand}`.toLowerCase();
  if (maker.includes("samsung")) return "samsung";
  if (device.xiaomiOs || /xiaomi|redmi|poco/.test(maker)) return "xiaomi";
  if (/oppo|oneplus|realme/.test(maker)) return "oppo";
  return "pixel";
}
