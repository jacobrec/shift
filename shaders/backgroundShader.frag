#version 100
precision mediump float;

varying vec2 fragTexCoord;
varying vec4 fragColor;

uniform sampler2D texture0;
uniform vec4 colDiffuse;

const float DESATURATE = 0.35;
const float HAZE = 0.18;
const vec3 HAZE_COLOR = vec3(0.78, 0.86, 0.95);

void main() {
	vec4 tex = texture2D(texture0, fragTexCoord);
	float luma = dot(tex.rgb, vec3(0.299, 0.587, 0.114));
	vec3 rgb = mix(tex.rgb, vec3(luma), DESATURATE);
	rgb = mix(rgb, HAZE_COLOR, HAZE);
	gl_FragColor = vec4(rgb, tex.a) * colDiffuse * fragColor;
}
