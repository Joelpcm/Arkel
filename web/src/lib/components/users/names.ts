import type { Role } from '$lib/api/types';
import { maybe } from '$lib/i18n';

/** The built-in roles are translated; the others have the name they were given. */
export const roleName = (role: Role) =>
	role.builtin ? (maybe(`role.${role.id}`) ?? role.name) : role.name;
