import { redirect } from '@sveltejs/kit';
import { getToken, initDesktopToken } from '#lib/auth';
import type { LayoutLoad } from './$types';

export const ssr = false;
export const prerender = false;

export const load: LayoutLoad = ({ url }) => {
	initDesktopToken();
	if (url.pathname !== '/setup' && getToken() === null) {
		redirect(307, '/setup');
	}
	return {};
};
