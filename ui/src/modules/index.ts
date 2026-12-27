/** Every module screen the interface knows. A module appears only if the engine lists it. */
import type { UiModule } from '../lib/modules/types';
import { real } from './real';

/** The Sandbox has the same screens as the real app; there are no samples of its own left. */
export const registry: UiModule[] = real;
