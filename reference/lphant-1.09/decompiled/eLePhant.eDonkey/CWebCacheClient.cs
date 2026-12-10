using System;
using System.Collections;
using eLePhant.Classes;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CWebCacheClient : CClient
{
	private CCachedBlock m_CachedBlock;

	private int m_Completado;

	public bool ConnectionEnded => m_Completado > 0;

	public bool Success => m_Completado > 1;

	public CWebCacheClient(CCachedBlock block)
		: base(CKernel.WebCache.Port, CKernel.WebCache.IP, 0u, 0, block.Element.File.FileHash)
	{
		if (block.Element.File == null)
		{
			m_Completado = 1;
			m_DownloadState = Protocol.DownloadState.None;
			m_WebCacheClientConnection = null;
			return;
		}
		m_CachedBlock = block;
		m_Software = 54u;
		m_DownloadElement = block.Element;
		CKernel.FilesList[DownFileHash].SourcesList.AddSource(this, ignoreMax: true);
		m_WebCacheClientConnection = new CWebCacheClientConnection(CKernel.WebCache.IP, CKernel.WebCache.Port, this);
		m_ARC4Encoder = new CMARC4Decoder(block.Key);
		byte[] inArray = m_ARC4Encoder.Decript(m_DownloadElement.File.FileHash);
		string text = Convert.ToBase64String(inArray);
		text = text.TrimEnd(new char[1] { '=' });
		text.Replace('/', '_');
		m_DownloadBlocks = new ArrayList();
		CFileBlock value = new CFileBlock
		{
			start = block.StartOffset,
			end = block.EndOffset,
			FileHash = DownFileHash,
			position = block.StartOffset
		};
		m_DownloadBlocks.Add(value);
		m_Completado = 0;
		m_UserName = CKernel.WebCache.Name;
		m_DownloadState = Protocol.DownloadState.Downloading;
		m_WebCacheClientConnection.GetURL(block.HostPort, "", block.StartOffset, block.EndOffset, text, 0u);
	}

	public override void OnDisconnectWebCacheDown(int reason)
	{
		if (m_Completado == 0)
		{
			m_Completado = 1;
		}
		m_DownloadState = Protocol.DownloadState.None;
		m_WebCacheClientConnection = null;
		m_CleanWebCacheBlocks();
		DownFileHash = null;
		if (m_DownloadElement != null)
		{
			m_DownloadElement.SourcesList.RemoveSource(this);
		}
	}

	protected void m_CleanWebCacheBlocks()
	{
		if (m_DownloadBlocks.Count > 0)
		{
			m_DownloadElement.File.RemoveRequestedBlock(m_CachedBlock.RealStartOffset, m_CachedBlock.RealEndOffset);
		}
		m_DownloadBlocks.Clear();
	}

	public override void ReceiveBlockWebCache(uint start, uint end, byte[] packet)
	{
		m_DownloadedBytes += (uint)packet.Length;
		CReceivedBlock cReceivedBlock = new CReceivedBlock();
		cReceivedBlock.Start = start;
		cReceivedBlock.End = end;
		cReceivedBlock.FileHash = DownFileHash;
		byte[] data = m_ARC4Encoder.Decript(packet);
		cReceivedBlock.Data = data;
		m_ProcessCacheReceivedBlock(cReceivedBlock);
	}

	private void m_ProcessCacheReceivedBlock(CReceivedBlock receivedBlock)
	{
		int i = 0;
		CKernel.GlobalStatistics.IncSessionDownWebCache(receivedBlock.Data.Length);
		lock (m_DownloadBlocks)
		{
			for (; i < m_DownloadBlocks.Count; i++)
			{
				CFileBlock cFileBlock = (CFileBlock)m_DownloadBlocks[i];
				if (cFileBlock.start > receivedBlock.Start || cFileBlock.end + 1 < receivedBlock.End)
				{
					continue;
				}
				if (cFileBlock.buffer == null)
				{
					cFileBlock.buffer = new byte[cFileBlock.end + 1 - cFileBlock.start];
				}
				cFileBlock.position = receivedBlock.End;
				Buffer.BlockCopy(receivedBlock.Data, 0, cFileBlock.buffer, (int)(receivedBlock.Start - cFileBlock.start), (int)(receivedBlock.End - receivedBlock.Start));
				if (cFileBlock.end + 1 == receivedBlock.End)
				{
					receivedBlock.Data = null;
					receivedBlock = null;
					bool flag;
					if (m_CachedBlock.RealStartOffset == cFileBlock.start && m_CachedBlock.RealEndOffset == cFileBlock.end)
					{
						CLog.Log(Constants.Log.Verbose, "Writted complete webcache block " + m_DownloadElement.File.FileName + " size:" + (m_CachedBlock.RealEndOffset - m_CachedBlock.RealStartOffset + 1));
						flag = m_DownloadElement.File.WriteBlock(m_CachedBlock.RealStartOffset, m_CachedBlock.RealEndOffset, cFileBlock.buffer);
						m_Completado = 2;
						m_DownloadState = Protocol.DownloadState.None;
					}
					else
					{
						CLog.Log(Constants.Log.Verbose, "Writted webcache truncated block " + m_DownloadElement.File.FileName + " size:" + (m_CachedBlock.RealEndOffset - m_CachedBlock.RealStartOffset + 1));
						byte[] array = new byte[m_CachedBlock.RealEndOffset - m_CachedBlock.RealStartOffset + 1];
						Buffer.BlockCopy(cFileBlock.buffer, (int)(m_CachedBlock.RealStartOffset - cFileBlock.start), array, 0, array.Length);
						flag = m_DownloadElement.File.WriteBlock(m_CachedBlock.RealStartOffset, m_CachedBlock.RealEndOffset, array);
						m_Completado = 2;
						m_DownloadState = Protocol.DownloadState.None;
					}
					if (!flag)
					{
						m_DownloadElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
						CKernel.FilesList.StopFile(m_DownloadElement.File.FileHash);
					}
					if (m_DownloadElement != null)
					{
						m_DownloadElement.Statistics.IncSessionDownloadWebCache(cFileBlock.end - cFileBlock.start + 1);
					}
					cFileBlock.buffer = null;
					cFileBlock = null;
					if (m_DownloadBlocks.Count > 0)
					{
						m_DownloadBlocks.RemoveAt(i);
					}
				}
				break;
			}
		}
	}
}
