export function f(serverState: string | undefined) { return { getServerState: serverState ? () => serverState : undefined }; } f("");
