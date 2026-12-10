<?xml version='1.0' encoding='utf-8' ?>
<xsl:stylesheet version="1.0" xmlns:xsl="http://www.w3.org/1999/XSL/Transform"><xsl:output method="html"/>
<xsl:include href="style.xsl" />

<xsl:template match="/">	
  <HTML>

	<!-- Set Formatting Characteristics -->
	<xsl:call-template name="style1"/>
      <HEAD>
			<xsl:element name="meta">
				<xsl:attribute name="http-equiv">Refresh</xsl:attribute>
				<xsl:attribute name="content"><![CDATA[40; URL=list.xml?sort=<%=sortField%>&type=<%=sortType%>&order=<%=sortOrder%>]]></xsl:attribute>
			</xsl:element> 
	<script language="JavaScript1.2" type="text/javascript"><![CDATA[
		function overTR(tr,color,color2){
			
			for (i=0; i< tr.childNodes.length; i++) {
					tr.getElementsByTagName("TD").item(i).cursor='Hand';tr.getElementsByTagName("TD").item(i).bgColor=color;tr.getElementsByTagName("TD").item(i).style.color=color2;
			}
			
		}
		
		function outTR(tr,color,color2){
		
			for (i=0; i< tr.childNodes.length; i++) {
					tr.getElementsByTagName("TD").item(i).bgColor=color;tr.getElementsByTagName("TD").item(i).style.color=color2;
			}	
		}				
		function sort2(field, tipo) //this client sort only works in explorer, so it is not used
		{
			var x = document.XMLDocument.selectSingleNode("files");
			var s = document.XSLDocument;
            var sortField =s.selectSingleNode("//xsl:sort/@select");
            var sortType=s.selectSingleNode("//xsl:sort/@data-type");
            sortField.value="@"+field;	
            sortType.value=tipo;
			ftable.innerHTML=x.transformNode(s);
		}
		
		function sort(field,tipo)
		{
			location.href="list.xml?sort=" + field + "&type=" + tipo + "&order=<%=NotSortOrder%>";
		}
				
		function changestate(filename, hash, action)
		{
			if (action=="can") {
				if (confirm("Realmente desea borrar el fichero: " + filename + "?")) {
					location.href="list.xml?id=" + hash + "&action=" + action+"&sort=<%=sortField%>&type=<%=sortType%>&order=<%=sortOrder%>";
				} else { 
					location.href="list.xml"+"?sort=<%=sortField%>&type=<%=sortType%>&order=<%=sortOrder%>";
				};
			}
			else {
				location.href="list.xml?id=" + hash + "&action=" + action+"&sort=<%=sortField%>&type=<%=sortType%>&order=<%=sortOrder%>";
			}
		}
		
		function changeprio(filename, hash, action)
		{
			location.href="list.xml?id=" + hash + "&action=" + action+"&sort=<%=sortField%>&type=<%=sortType%>&order=<%=sortOrder%>";
		}
		]]>
	</script>
      </HEAD>

      <BODY>
      <form action="list.xml?sort=<%=sortField%>$type=<%=sortType%>$order=<%=sortOrder%>"  method="get">
		<input type="submit" name="Submit2"  value="<%=LBL_ADDLINK%>"/>      
		<input name="elink" type="text" size="100" id="elink"/>
      </form>
   	 <div id="ftable">
		<xsl:apply-templates select="files"/>
		
	</div>
      </BODY>
    </HTML>
 
</xsl:template>

<xsl:template match="files">
	<table border="0" cellpadding="0" cellspacing="0">
	<xsl:call-template name="tableheader"/>	

		<xsl:for-each select="/files/file">
		<xsl:sort order="<%=sortOrder%>" select="@<%=sortField%>" data-type="<%=sortType%>"/> 
		<tr onmouseover="overTR(this,'#316ac5','#ffffff');" onmouseout="outTR(this,'#ffffff','#000000');" style="cursor:pointer; cursor:hand">
		<td nowrap="nowrap" width="380" valign="middle"><div style="overflow: hidden;text-overflow:ellipsis;height:14;width=380"><xsl:value-of select="@name"/></div></td>
		<td nowrap="nowrap"><select name="state_select" class="normal">		
				<xsl:attribute name="onchange">
					changestate('<xsl:value-of select="@name"/>','<xsl:value-of select="@hash"/>',this.options[this.selectedIndex].value )
				</xsl:attribute>				
				<xsl:if test="@state='0'">
				<option value='res' selected="selected"><%=LBL_READY%></option>
				<option value='stp'><%=LBL_STOPPED%></option>
				</xsl:if>
				<xsl:if test="@state='2'">
				<option value='res'><%=LBL_READY%></option>
				<option value='stp' selected="selected"><%=LBL_STOPPED%></option>
				</xsl:if>
				<xsl:if test="@state='1'">
				<option value='res'><%=LBL_READY%></option>
				<option value='stp' selected="selected"><%=LBL_STOPPED%></option>
				</xsl:if>
				<option value='can'><%=LBL_CANCEL%></option>
				</select></td>
		<td nowrap="nowrap">
			<xsl:choose>
				<xsl:when test='@size div 1073741824.0 &gt;= 1'>
					<xsl:value-of select='format-number(@size div 1073741824.0, "#,##0.0 GB")'/>
				</xsl:when>
				<xsl:when test='@size div 1048576.0 &gt;= 1'>
					<xsl:value-of select='format-number(@size div 1048576.0, "#,##0.0 MB")'/>
				</xsl:when>
				<xsl:when test='@size div 1024.0 &gt;= 1'>
					<xsl:value-of select='format-number(@size div 1024.0, "#,##0.0 KB")'/>
				</xsl:when>
				<xsl:otherwise>
					<xsl:value-of select='format-number(@size, "#,##0.0 B")'/>
				</xsl:otherwise>
			</xsl:choose>
		</td>
		<td nowrap="nowrap"><xsl:value-of select="@speed"/> KB/s</td>
		<td nowrap="nowrap">
			<xsl:choose>
				<xsl:when test='@transferred div 1073741824.0 &gt;= 1'>
					<xsl:value-of select='format-number(@transferred div 1073741824.0, "#,##0.0 GB")'/>
				</xsl:when>
				<xsl:when test='@transferred div 1048576.0 &gt;= 1'>
					<xsl:value-of select='format-number(@transferred div 1048576.0, "#,##0.0 MB")'/>
				</xsl:when>
				<xsl:when test='@transferred div 1024.0 &gt;= 1'>
					<xsl:value-of select='format-number(@transferred div 1024.0, "#,##0.0 KB")'/>
				</xsl:when>
				<xsl:otherwise>
					<xsl:value-of select='format-number(@transferred, "#,##0.0 B")'/>
				</xsl:otherwise>
			</xsl:choose>
		</td>		
		<td nowrap="nowrap">
			<xsl:choose>
				<xsl:when test='@remaining div 1073741824.0 &gt;= 1'>
					<xsl:value-of select='format-number(@remaining div 1073741824.0, "#,##0.0 GB")'/>
				</xsl:when>
				<xsl:when test='@remaining div 1048576.0 &gt;= 1'>
					<xsl:value-of select='format-number(@remaining div 1048576.0, "#,##0.0 MB")'/>
				</xsl:when>
				<xsl:when test='@remaining div 1024.0 &gt;= 1'>
					<xsl:value-of select='format-number(@remaining div 1024.0, "#,##0.0 KB")'/>
				</xsl:when>
				<xsl:otherwise>
					<xsl:value-of select='format-number(@remaining, "#,##0.0 B")'/>
				</xsl:otherwise>
			</xsl:choose>
		</td>		
		<td nowrap="nowrap"><xsl:value-of select="@sources"/></td>
		<td nowrap="nowrap"><xsl:value-of select="@usefulsources"/></td>
		<td nowrap="nowrap"><xsl:value-of select="@downloading"/></td>
		<td nowrap="nowrap"><IMG width="90" height="15"><xsl:attribute name="src"><xsl:value-of select="@hash" />.gif</xsl:attribute></IMG></td>
		<td nowrap="nowrap"><select name="prio_select" class="normal">		
				<xsl:attribute name="onchange">
					changeprio('<xsl:value-of select="@name"/>','<xsl:value-of select="@hash"/>',this.options[this.selectedIndex].value )
				</xsl:attribute>				
				<xsl:if test="@priority='<%=LBL_LOW%>'">
					<option value='doprlo' selected="selected"><%=LBL_LOW%></option>
					<option value='doprno'><%=LBL_NORMAL%></option>
					<option value='doprhi'><%=LBL_HIGH%></option>
				</xsl:if>
				<xsl:if test="@priority='<%=LBL_NORMAL%>'">
					<option value='doprlo'><%=LBL_LOW%></option>
					<option value='doprno' selected="selected"><%=LBL_NORMAL%></option>
					<option value='doprhi'><%=LBL_HIGH%></option>
				</xsl:if>
				<xsl:if test="@priority='<%=LBL_HIGH%>'">
					<option value='doprlo'><%=LBL_LOW%></option>
					<option value='doprno'><%=LBL_NORMAL%></option>
					<option value='doprhi' selected="selected"><%=LBL_HIGH%></option>
				</xsl:if>
				</select></td>
		<td nowrap="nowrap"><xsl:value-of select="@estimated"/></td>
		<td nowrap="nowrap"><xsl:value-of select="@category"/></td>
		</tr>

		</xsl:for-each>
	</table>

	<xsl:apply-templates/>
</xsl:template>


<xsl:template name="tableheader">
		<tr>
		<th nowrap="nowrap"><xsl:text>&#xA0;</xsl:text><a href="#" onClick="sort('name','text')"><%=LBL_FILENAME%></a><xsl:text>&#xA0;</xsl:text></th>
		<th nowrap="nowrap"><xsl:text>&#xA0;</xsl:text><a href="#" onClick="sort('state','text')"><%=LBL_STATUS%></a><xsl:text>&#xA0;</xsl:text></th>
		<th nowrap="nowrap"><xsl:text>&#xA0;</xsl:text><a href="#" onClick="sort('size','number')"><%=LBL_SIZE%></a><xsl:text>&#xA0;</xsl:text></th>
		<th nowrap="nowrap"><xsl:text>&#xA0;</xsl:text><a href="#" onClick="sort('speed','number')"><%=LBL_SPEED%></a><xsl:text>&#xA0;</xsl:text></th>
		<th nowrap="nowrap"><xsl:text>&#xA0;</xsl:text><a href="#" onClick="sort('transferred','number')"><%=LBL_COMPLETED%></a><xsl:text>&#xA0;</xsl:text></th>
		<th nowrap="nowrap"><xsl:text>&#xA0;</xsl:text><a href="#" onClick="sort('remaining','number')"><%=LBL_REMAINING%></a><xsl:text>&#xA0;</xsl:text></th>
		<th nowrap="nowrap"><xsl:text>&#xA0;</xsl:text><a href="#" onClick="sort('sources','number')"><%=LBL_SOURCES%></a><xsl:text>&#xA0;</xsl:text></th>
		<th nowrap="nowrap"><xsl:text>&#xA0;</xsl:text><a href="#" onClick="sort('usefulsources','number')"><%=LBL_USEFULLSOURCES%></a><xsl:text>&#xA0;</xsl:text></th>
		<th nowrap="nowrap"><xsl:text>&#xA0;</xsl:text><a href="#" onClick="sort('downloading','number')"><%=LBL_TRANSFERS%></a><xsl:text>&#xA0;</xsl:text></th>
		<th nowrap="nowrap"><xsl:text>&#xA0;</xsl:text><%=LBL_PROGRESS%><xsl:text>&#xA0;</xsl:text></th>
		<th nowrap="nowrap"><xsl:text>&#xA0;</xsl:text><a href="#" onClick="sort('priority','text')"><%=LBL_PRIORITY%></a><xsl:text>&#xA0;</xsl:text></th>
		<th nowrap="nowrap"><xsl:text>&#xA0;</xsl:text><a href="#" onClick="sort('estimated','text')"><%=LBL_ESTIMATED%></a><xsl:text>&#xA0;</xsl:text></th>
		<th nowrap="nowrap"><xsl:text>&#xA0;</xsl:text><a href="#" onClick="sort('category','text')"><%=LBL_CATEGORY%></a><xsl:text>&#xA0;</xsl:text></th>
		</tr>
</xsl:template>

</xsl:stylesheet>
