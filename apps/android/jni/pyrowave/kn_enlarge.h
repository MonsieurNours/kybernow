// Les deux passes qui agrandissent l'image PyroWave (docs/agrandissement.md) :
// de l'image RVB à sa taille vers l'image agrandie (EASU), puis vers la cible,
// plus nette (RCAS). Rien ici ne dépend de PyroWave : l'essai hors ligne les
// passe seules (`kn_enlarge_test`). À inclure après volk.h.
#ifndef KN_ENLARGE_H
#define KN_ENLARGE_H

#include <cstdint>
#include <initializer_list>

namespace kn_enlarge
{
const uint32_t full_vert[] = {
#include "present.vert.inc"
};
const uint32_t easu_frag[] = {
#include "easu.frag.inc"
};
const uint32_t rcas_frag[] = {
#include "rcas.frag.inc"
};

struct Push
{
	float from[2], to[2], sharpness;
};

inline void barrier(VkCommandBuffer cmd, VkImage image, VkImageLayout from, VkImageLayout to, bool reads)
{
	VkImageMemoryBarrier2 b = { VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER_2 };
	b.srcStageMask = reads ? VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT : VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT;
	b.srcAccessMask = reads ? VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT : 0;
	b.dstStageMask = reads ? VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT : VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT;
	b.dstAccessMask = reads ? VK_ACCESS_2_SHADER_SAMPLED_READ_BIT : VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT;
	b.oldLayout = from;
	b.newLayout = to;
	b.srcQueueFamilyIndex = b.dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
	b.image = image;
	b.subresourceRange = { VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1 };
	VkDependencyInfo dep = { VK_STRUCTURE_TYPE_DEPENDENCY_INFO };
	dep.imageMemoryBarrierCount = 1;
	dep.pImageMemoryBarriers = &b;
	vkCmdPipelineBarrier2(cmd, &dep);
}

// Ouvre le dessin sur toute la cible ; son contenu ancien ne sert pas.
inline void begin(VkCommandBuffer cmd, VkImageView view, VkExtent2D size)
{
	VkRenderingAttachmentInfo color = { VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO };
	color.imageView = view;
	color.imageLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL;
	color.loadOp = VK_ATTACHMENT_LOAD_OP_DONT_CARE;
	color.storeOp = VK_ATTACHMENT_STORE_OP_STORE;
	VkRenderingInfo ri = { VK_STRUCTURE_TYPE_RENDERING_INFO };
	ri.renderArea = { { 0, 0 }, size };
	ri.layerCount = 1;
	ri.colorAttachmentCount = 1;
	ri.pColorAttachments = &color;
	vkCmdBeginRendering(cmd, &ri);
	VkViewport viewport = { 0, 0, float(size.width), float(size.height), 0, 1 };
	VkRect2D scissor = { { 0, 0 }, size };
	vkCmdSetViewport(cmd, 0, 1, &viewport);
	vkCmdSetScissor(cmd, 0, 1, &scissor);
}

// Les deux nuanceurs, pour un format d'écran : longs à préparer, donc sur un
// autre fil. Ils servent à toutes les tailles.
struct Shaders
{
	VkDevice device = VK_NULL_HANDLE;
	VkFormat format = VK_FORMAT_UNDEFINED;
	VkDescriptorSetLayout set_layout = VK_NULL_HANDLE;
	VkPipelineLayout layout = VK_NULL_HANDLE;
	VkPipeline pipelines[2] = {};

	bool create(VkDevice d, VkFormat fmt)
	{
		destroy();
		device = d;
		format = fmt;
		if (make())
			return true;
		destroy();
		return false;
	}

	// Puce graphique au repos.
	void destroy()
	{
		if (!device)
			return;
		for (auto p : pipelines)
			vkDestroyPipeline(device, p, nullptr);
		vkDestroyPipelineLayout(device, layout, nullptr);
		vkDestroyDescriptorSetLayout(device, set_layout, nullptr);
		*this = {};
	}

private:
	bool make()
	{
		VkDescriptorSetLayoutBinding b = { 0, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, nullptr };
		VkDescriptorSetLayoutCreateInfo li = { VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO };
		li.bindingCount = 1;
		li.pBindings = &b;
		if (vkCreateDescriptorSetLayout(device, &li, nullptr, &set_layout) != VK_SUCCESS)
			return false;
		VkPushConstantRange range = { VK_SHADER_STAGE_FRAGMENT_BIT, 0, sizeof(Push) };
		VkPipelineLayoutCreateInfo pl = { VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO };
		pl.setLayoutCount = 1;
		pl.pSetLayouts = &set_layout;
		pl.pushConstantRangeCount = 1;
		pl.pPushConstantRanges = &range;
		if (vkCreatePipelineLayout(device, &pl, nullptr, &layout) != VK_SUCCESS)
			return false;
		VkShaderModule vert = module(full_vert, sizeof(full_vert)), easu = module(easu_frag, sizeof(easu_frag)), rcas = module(rcas_frag, sizeof(rcas_frag));
		bool ok = vert && easu && rcas && pipeline(vert, easu, pipelines[0]) && pipeline(vert, rcas, pipelines[1]);
		for (auto m : { vert, easu, rcas })
			vkDestroyShaderModule(device, m, nullptr);
		return ok;
	}

	VkShaderModule module(const uint32_t *code, size_t size)
	{
		VkShaderModuleCreateInfo sm = { VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO };
		sm.codeSize = size;
		sm.pCode = code;
		VkShaderModule m = VK_NULL_HANDLE;
		return vkCreateShaderModule(device, &sm, nullptr, &m) == VK_SUCCESS ? m : VK_NULL_HANDLE;
	}

	bool pipeline(VkShaderModule vert, VkShaderModule frag, VkPipeline &out)
	{
		VkPipelineShaderStageCreateInfo stages[2] = {};
		stages[0] = { VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO, nullptr, 0, VK_SHADER_STAGE_VERTEX_BIT, vert, "main" };
		stages[1] = { VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO, nullptr, 0, VK_SHADER_STAGE_FRAGMENT_BIT, frag, "main" };
		VkPipelineVertexInputStateCreateInfo vi = { VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO };
		VkPipelineInputAssemblyStateCreateInfo ia = { VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO };
		ia.topology = VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST;
		VkPipelineViewportStateCreateInfo vp = { VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO };
		vp.viewportCount = vp.scissorCount = 1;
		VkPipelineRasterizationStateCreateInfo rs = { VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO };
		rs.lineWidth = 1.0f;
		VkPipelineMultisampleStateCreateInfo ms = { VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO };
		ms.rasterizationSamples = VK_SAMPLE_COUNT_1_BIT;
		VkPipelineColorBlendAttachmentState att = {};
		att.colorWriteMask = 0xf;
		VkPipelineColorBlendStateCreateInfo cb = { VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO };
		cb.attachmentCount = 1;
		cb.pAttachments = &att;
		VkDynamicState dyn[] = { VK_DYNAMIC_STATE_VIEWPORT, VK_DYNAMIC_STATE_SCISSOR };
		VkPipelineDynamicStateCreateInfo ds = { VK_STRUCTURE_TYPE_PIPELINE_DYNAMIC_STATE_CREATE_INFO };
		ds.dynamicStateCount = 2;
		ds.pDynamicStates = dyn;
		VkPipelineRenderingCreateInfo rendering = { VK_STRUCTURE_TYPE_PIPELINE_RENDERING_CREATE_INFO };
		rendering.colorAttachmentCount = 1;
		rendering.pColorAttachmentFormats = &format;
		VkGraphicsPipelineCreateInfo info = { VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO, &rendering };
		info.stageCount = 2;
		info.pStages = stages;
		info.pVertexInputState = &vi;
		info.pInputAssemblyState = &ia;
		info.pViewportState = &vp;
		info.pRasterizationState = &rs;
		info.pMultisampleState = &ms;
		info.pColorBlendState = &cb;
		info.pDynamicState = &ds;
		info.layout = layout;
		return vkCreateGraphicsPipelines(device, VK_NULL_HANDLE, 1, &info, nullptr, &out) == VK_SUCCESS;
	}
};

struct Passes
{
	VkDevice device = VK_NULL_HANDLE;
	const Shaders *shaders = nullptr;
	VkExtent2D from = {}, to = {};
	// À la taille reçue (c'est là que l'app dessine), puis agrandie.
	VkImage images[2] = {};
	VkDeviceMemory memory[2] = {};
	VkImageView views[2] = {};
	VkSampler sampler = VK_NULL_HANDLE;
	VkDescriptorPool pool = VK_NULL_HANDLE;
	VkDescriptorSet sets[2] = {};
	bool made = false;

	bool ready(VkExtent2D f, VkExtent2D t) const
	{
		return made && f.width == from.width && f.height == from.height && t.width == to.width && t.height == to.height;
	}

	// Puce graphique au repos.
	void destroy()
	{
		if (!device)
			return;
		for (int i = 0; i < 2; i++)
		{
			vkDestroyImageView(device, views[i], nullptr);
			vkDestroyImage(device, images[i], nullptr);
			vkFreeMemory(device, memory[i], nullptr);
		}
		vkDestroyDescriptorPool(device, pool, nullptr);
		vkDestroySampler(device, sampler, nullptr);
		*this = {};
	}

	// `sh` leur survit. `memory_type` : le type de mémoire de la puce pour ces bits. Faux : tout est rendu.
	template <typename F>
	bool create(const Shaders &sh, VkExtent2D f, VkExtent2D t, F memory_type)
	{
		destroy();
		device = sh.device;
		shaders = &sh;
		from = f;
		to = t;
		made = make(memory_type);
		if (made)
			return true;
		destroy();
		return false;
	}

	// L'image à sa taille est dessinée dans `images[0]` (prête à être lue) :
	// l'agrandit, puis la pose, plus nette, sur la cible, prête à être dessinée.
	void record(VkCommandBuffer cmd, VkImageView target, float sharpness)
	{
		barrier(cmd, images[1], VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL, false);
		pass(cmd, 0, views[1], from, sharpness);
		barrier(cmd, images[1], VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, true);
		pass(cmd, 1, target, to, sharpness);
	}

private:
	void pass(VkCommandBuffer cmd, int i, VkImageView target, VkExtent2D size, float sharpness)
	{
		begin(cmd, target, to);
		vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, shaders->pipelines[i]);
		vkCmdBindDescriptorSets(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, shaders->layout, 0, 1, &sets[i], 0, nullptr);
		Push p = { { float(size.width), float(size.height) }, { float(to.width), float(to.height) }, sharpness };
		vkCmdPushConstants(cmd, shaders->layout, VK_SHADER_STAGE_FRAGMENT_BIT, 0, sizeof(p), &p);
		vkCmdDraw(cmd, 3, 1, 0, 0);
		vkCmdEndRendering(cmd);
	}

	template <typename F>
	bool make(F memory_type)
	{
		VkSamplerCreateInfo si = { VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO };
		si.addressModeU = si.addressModeV = si.addressModeW = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE;
		if (vkCreateSampler(device, &si, nullptr, &sampler) != VK_SUCCESS)
			return false;
		VkDescriptorPoolSize size = { VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 2 };
		VkDescriptorPoolCreateInfo dp = { VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO };
		dp.maxSets = 2;
		dp.poolSizeCount = 1;
		dp.pPoolSizes = &size;
		if (vkCreateDescriptorPool(device, &dp, nullptr, &pool) != VK_SUCCESS)
			return false;
		VkDescriptorSetLayout both[2] = { shaders->set_layout, shaders->set_layout };
		VkDescriptorSetAllocateInfo da = { VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO };
		da.descriptorPool = pool;
		da.descriptorSetCount = 2;
		da.pSetLayouts = both;
		if (vkAllocateDescriptorSets(device, &da, sets) != VK_SUCCESS)
			return false;
		for (int i = 0; i < 2; i++)
			if (!image(i, i ? to : from, memory_type))
				return false;
		return true;
	}

	template <typename F>
	bool image(int i, VkExtent2D size, F memory_type)
	{
		VkImageCreateInfo ii = { VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO };
		ii.imageType = VK_IMAGE_TYPE_2D;
		ii.format = shaders->format;
		ii.extent = { size.width, size.height, 1 };
		ii.mipLevels = 1;
		ii.arrayLayers = 1;
		ii.samples = VK_SAMPLE_COUNT_1_BIT;
		ii.tiling = VK_IMAGE_TILING_OPTIMAL;
		ii.usage = VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT;
		if (vkCreateImage(device, &ii, nullptr, &images[i]) != VK_SUCCESS)
			return false;
		VkMemoryRequirements req;
		vkGetImageMemoryRequirements(device, images[i], &req);
		VkMemoryAllocateInfo ai = { VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO };
		ai.allocationSize = req.size;
		ai.memoryTypeIndex = memory_type(req.memoryTypeBits);
		if (vkAllocateMemory(device, &ai, nullptr, &memory[i]) != VK_SUCCESS || vkBindImageMemory(device, images[i], memory[i], 0) != VK_SUCCESS)
			return false;
		VkImageViewCreateInfo vi = { VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO };
		vi.image = images[i];
		vi.viewType = VK_IMAGE_VIEW_TYPE_2D;
		vi.format = shaders->format;
		vi.subresourceRange = { VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1 };
		if (vkCreateImageView(device, &vi, nullptr, &views[i]) != VK_SUCCESS)
			return false;
		VkDescriptorImageInfo info = { sampler, views[i], VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL };
		VkWriteDescriptorSet w = { VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET };
		w.dstSet = sets[i];
		w.descriptorCount = 1;
		w.descriptorType = VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER;
		w.pImageInfo = &info;
		vkUpdateDescriptorSets(device, 1, &w, 0, nullptr);
		return true;
	}
};
} // namespace kn_enlarge

#endif
