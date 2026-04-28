export type ConnectionStatus = "connected" | "disconnected" | "unknown";

export interface BtDevice {
  /** WinRT DeviceInformation.Id (containerId / device interface) */
  id: string;
  /** Bluetooth address as 12-hex string, e.g. "AABBCCDDEEFF" */
  address: string;
  name: string;
  /** Connection state from WinRT */
  status: ConnectionStatus;
  /** True if classic BR/EDR (most headphones), false if BLE-only */
  is_classic: boolean;
  /** Whether device is paired with this PC */
  paired: boolean;
  /** Optional class-of-device derived icon hint */
  kind: "headphones" | "speaker" | "phone" | "keyboard" | "mouse" | "generic";
}

export interface RadioState {
  available: boolean;
  on: boolean;
}
