import { redirect } from '@sveltejs/kit';
import { getToken } from '#lib/auth';

export const ssr = false;
export const prerender = false;

export function load({ url }) {
	if (url.pathname !== '/setup' && getToken() === null) {
		redirect(307, '/setup');
	}
	return {};
}
