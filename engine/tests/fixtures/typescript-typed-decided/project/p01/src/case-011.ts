type Props = { (): void; dependsOnOwnProps?: boolean }; export function f(mapToProps: Props) { return mapToProps.dependsOnOwnProps ? Boolean(mapToProps.dependsOnOwnProps) : mapToProps.length !== 1; }
